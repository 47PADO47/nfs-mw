//! A rolling run on the open road. Keep the live driver, streaming, traffic and police.
//! The normal event grid would move both cars and enter the career results flow.

use crate::hud::Prompt;
use crate::input::{Action, ActionState};
use crate::modding::road_feed;
use crate::scenes::world::{
    View, WorldScene,
    ai::{ModelState, RacerSpawn, TrafficWorld},
    road::Spawn,
    space,
};
use crate::scenes::world::{entry_zones::ZoneKind, gps::Guide};
use blackbox_race::Gate;
use blackbox_roads::{Goal, LaneType, NavKind, RoadNav, Route, SegmentFilter, SplitMix};
use glam::Vec3;
use nfsmw_modding::abi::{
    BbVec3,
    road::{RoadOrder, RoadState, order, phase},
};
use std::sync::Arc;

const SLOT: usize = 1;

pub(super) struct Leg {
    route: Arc<Route>,
    finish: Gate,
    last: [Vec3; 2],
    time: f32,
}

fn pose(scene: &WorldScene) -> Option<Goal> {
    let car = scene.players.lead()?;
    let heading = car.heading();
    Some(Goal {
        position: Vec3::from(space::to_physics(car.position())),
        forward: Vec3::new(-heading.sin(), 0., heading.cos()),
    })
}

fn along(traffic: &TrafficWorld, start: Goal, meters: f32, seed: u64) -> Option<Goal> {
    let (net, index) = traffic.road_graph();
    let mut nav = RoadNav::new(NavKind::Direction, LaneType::Racing, SegmentFilter::default());
    let sign = meters.signum();
    if !nav.init_at_point(net, index, start.position, start.forward * sign, true) {
        return None;
    }
    let mut rng = SplitMix(seed);
    let mut left = meters.abs();
    while left > 0. {
        nav.advance(net, left.min(80.), start.forward * sign, &mut rng);
        if nav.dead_end {
            return None;
        }
        left -= 80.;
    }
    Some(Goal { position: nav.position, forward: nav.forward * sign })
}

impl WorldScene {
    pub(super) fn road_aim(&self, skill: f32) -> Option<crate::scenes::world::ai::RaceAim> {
        let leg = self.race_mods.run.as_ref()?.leg.as_ref()?;
        Some(crate::scenes::world::ai::RaceAim {
            goal: Some(leg.finish.centre + leg.finish.forward * 15.),
            leg: Some(0),
            route: Some(leg.route.clone()),
            skill,
        })
    }

    fn put_driver(&mut self, model: &str, skill: f32, offset: f32, speed: f32) -> Option<bool> {
        let start = pose(self)?;
        let drive = self.players.lead()?;
        let traffic = self.traffic.as_mut()?;
        match traffic.racer_model_state(model) {
            ModelState::Pending => {
                traffic.request_racer_model(model);
                return Some(false);
            }
            ModelState::Failed => return None,
            ModelState::Loaded => {}
        }
        let spot = along(traffic, start, offset, 0)?;
        let dir = space::to_render(spot.forward.to_array());
        let spawn = Spawn { position: space::to_render(spot.position.to_array()), heading: dir.y.atan2(dir.x) };
        if spot.position.distance(start.position) < 7.
            || spot.forward.dot(start.forward) < 0.45
            || traffic.car_census().iter().any(|(_, pos, _, _)| pos.distance(spawn.position) < 7.)
        {
            return Some(false);
        }
        let spec = RacerSpawn {
            id: SLOT,
            model: model.into(),
            physics: None,
            spawn,
            ai: nfsmw_data::pursuit::ai_vehicle(self.physics.database(), model),
            player: drive.ai_performance(),
            player_nitrous: drive.nitrous_hardware(),
            bias: [0.3; 3],
            base_skill: skill,
            speed,
            held: false,
            person: None,
        };
        traffic.spawn_racer(&spec, self.residency.collision(), &self.physics.surfaces).then_some(true)
    }

    fn road_leg(&mut self, meters: f32) -> Option<Leg> {
        let start = pose(self)?;
        let traffic = self.traffic.as_ref()?;
        let (_, rival, _) = traffic.racers().find(|r| r.0 == SLOT)?;
        let lines = self.scenery_groups.active_barriers(traffic.track_barriers());
        // A regular event can lift district barriers. Free roam must keep them, even when
        // the route search fell back to opening a blocked end. Try a nearer finish first.
        for (seed, scale) in [(0, 1.), (0, 0.8), (1, 1.), (2, 0.75), (3, 0.6)] {
            let traffic = self.traffic.as_mut()?;
            let distance = meters * scale;
            let Some(goal) = along(traffic, start, distance, seed) else { continue };
            if goal.position.distance(start.position) < distance * 0.4 {
                continue;
            }
            let finish = Gate::new(goal.position, goal.forward, Vec3::Y, [4., 32., 8.]);
            let route = traffic.build_race_route(start, std::slice::from_ref(&finish), &lines);
            // build_race_route clears its temporary barrier flags on return. Restore the
            // free-roam flags for GPS, police and the next search, including on failure.
            traffic.mark_road_barriers(lines.clone(), false);
            let graph = traffic.road_graph().0;
            let open = SegmentFilter { open: true, ..Default::default() };
            if route.steps.is_empty()
                || route.length < distance * 0.6
                || route.length > distance * 1.5
                || route.steps.iter().any(|step| !open.allows(graph.segment(step.segment)))
            {
                continue;
            }
            let target = space::to_render(goal.position.to_array()).truncate().to_array();
            let route = Arc::new(route);
            if !self.route_to_within(Some(target), 250.) {
                continue;
            }
            let traffic = self.traffic.as_mut()?;
            traffic.set_racer_route(SLOT, route.clone());
            let driver = traffic.racer_mut(SLOT)?;
            driver.set_goal(Some(goal.position + goal.forward * 15.));
            driver.set_leg(Some(0));
            log::info!(
                "road run: rolling at {:.1} m/s, {:.0} m to {target:?}",
                self.players.lead()?.speed(),
                route.length
            );
            return Some(Leg { route, finish, last: [start.position, rival], time: 0. });
        }
        None
    }
}

pub(in crate::scenes::world) struct Run {
    spawn: RoadOrder,
    loaded: bool,
    prompt: Option<Prompt>,
    accepted: bool,
    idle: f32,
    leg: Option<Leg>,
    previous: Option<Guide>,
    crossed: u32,
}

fn accepted(card: &crate::hud::InteractPopup, prompt: &Prompt, input: &ActionState) -> bool {
    card.is_up() && !card.is_flashing() && card.drawn() == Some(prompt) && input.just_pressed(Action::Interact)
}

#[cfg(test)]
#[test]
fn road_run_interact_requires_the_visible_offer() {
    use bevy_input::keyboard::KeyCode;
    let bindings = crate::input::Bindings::default();
    let mut keys = ActionState::default();
    keys.update_for_test(&bindings, &[], &[], false);
    keys.update_for_test(&bindings, &[KeyCode::Enter], &[], false);
    let mut popup = crate::hud::InteractPopup::default();
    let offer = Prompt::text("Test".into(), "Enter".into());
    popup.set_target(Some(offer.clone()));
    assert!(!accepted(&popup, &offer, &keys));
    popup.update(0.5);
    assert!(accepted(&popup, &offer, &keys));
    assert!(!accepted(&popup, &offer, &ActionState::default()));
    popup.flash(offer.clone(), 1.);
    assert!(!accepted(&popup, &offer, &keys));
}

impl Run {
    fn new(spawn: RoadOrder) -> Self {
        Self { spawn, loaded: false, prompt: None, accepted: false, idle: 0., leg: None, previous: None, crossed: 0 }
    }

    fn observe(&mut self, scene: &WorldScene, s: &mut RoadState) -> Option<()> {
        let t = scene.traffic.as_ref()?;
        let (_, pos, _) = t.racers().find(|r| r.0 == SLOT)?;
        let player = pose(scene)?.position;
        s.gap = player.distance(pos);
        s.position = BbVec3::from_array(space::to_render(pos.to_array()).to_array());
        s.accepted = u32::from(std::mem::take(&mut self.accepted));
        s.phase = phase::CRUISING;
        let Some(leg) = &mut self.leg else { return Some(()) };
        s.phase = phase::RUNNING;
        leg.time += s.dt;
        s.length = leg.route.length;
        for (i, p) in [player, pos].into_iter().enumerate() {
            let moved = p.distance(leg.last[i]);
            if moved > super::route::MAX_MOVE && i == 0 {
                return None;
            }
            if moved <= super::route::MAX_MOVE && self.crossed == 0 && leg.finish.touches(leg.last[i], p) {
                self.crossed = i as u32 + 1;
            }
            leg.last[i] = p;
            let hit = leg.route.locate(t.road_graph().0, p, 0..1)?;
            s.progress[i] = hit.distance;
            s.deviation[i] = hit.gap.max(hit.rise.abs());
        }
        s.crossed = self.crossed;
        (leg.time < 600.).then_some(())
    }
}

impl WorldScene {
    fn on_road(&self, running: bool) -> bool {
        if self.race.is_some()
            || self.queued_race.is_some()
            || self.split_on()
            || self.coop.is_some()
            || self.is_net_client()
            || self.rules.seed.is_some()
            || !matches!(self.view, View::Chase)
            || self.nis.is_playing()
            || self.story_movie.is_playing()
            || self.garage_open
            || !self.entry.interior.is_outside()
            || self.career.chase.is_some()
            || self.career.safe_house_drive.waiting
            || self.career.safe_house_drive.machine.is_some()
            || self.career.handle.with(|c| c.stage() > 15).unwrap_or(false)
        {
            return false;
        }
        let Some(d) = self.players.lead().filter(|d| d.has_sim() && d.waiting_for_road().is_none()) else {
            return false;
        };
        let Some(t) = self.traffic.as_ref() else { return false };
        if t.is_busted() {
            return false;
        }
        if running {
            return true;
        }
        if t.is_pursuing() || (self.race_mods.run.is_none() && !self.ready_for_benchmark()) {
            return false;
        }
        !self.entry.zones.zones.iter().any(|z| {
            let margin = match z.kind {
                ZoneKind::SafeHouse => 65.,
                _ => 4.,
            };
            z.centre.distance_squared(d.position()) < (z.radius + margin).powi(2)
        })
    }

    pub(in crate::scenes::world) fn road_card(&mut self, input: &ActionState, dt: f32) -> bool {
        let Some(run) = &mut self.race_mods.run else { return false };
        let Some(prompt) = run.prompt.as_ref() else {
            if run.leg.is_none() {
                return false;
            }
            self.entry.popup.set_target(None);
            self.entry.popup.update(dt);
            return true;
        };
        let card = &mut self.entry.popup;
        if run.leg.is_some() {
            card.live_line(prompt.clone());
        } else {
            run.accepted |= accepted(card, prompt, input);
            card.set_target(Some(prompt.clone()));
        }
        card.update(dt);
        true
    }

    pub(super) fn clear_road_driver(&mut self) {
        if let Some(run) = self.race_mods.run.take() {
            self.release_driver(*run);
        }
    }

    fn release_driver(&mut self, run: Run) {
        if let Some(guide) = run.previous {
            self.guide = guide;
        }
        if run.loaded
            && let Some(t) = self.traffic.as_mut()
        {
            t.remove_racer(SLOT);
        }
    }

    pub(super) fn step_road(&mut self, dt: f32) {
        if !road_feed::subscribed() && self.race_mods.run.is_none() {
            return;
        }
        let cmd = road_feed::take();
        let running = self.race_mods.run.as_ref().is_some_and(|r| r.leg.is_some());
        if !self.on_road(running) {
            self.clear_road_driver();
            return road_feed::publish(RoadState::default());
        }
        let mut state = RoadState {
            phase: phase::READY,
            dt,
            speed: self.players.lead().map_or(0., |d| d.speed().abs()),
            heat: self.traffic.as_ref().map_or(1., |t| t.vehicle_heat()),
            career: u32::from(self.career.handle.is_active()),
            ..Default::default()
        };
        if let Some(c) = cmd.filter(|c| c.action == order::SPAWN)
            && self.race_mods.run.is_none()
        {
            self.race_mods.run = Some(Box::new(Run::new(c)));
        }
        let Some(mut run) = self.race_mods.run.take() else { return road_feed::publish(state) };
        let keep = self.drive_road(&mut run, cmd, &mut state);
        match keep {
            Some(true) => self.race_mods.run = Some(run),
            other => {
                self.release_driver(*run);
                if other.is_none() {
                    state.phase = phase::FAILED;
                }
            }
        }
        road_feed::publish(state);
    }

    fn drive_road(&mut self, run: &mut Run, cmd: Option<RoadOrder>, s: &mut RoadState) -> Option<bool> {
        run.idle += s.dt;
        if cmd.is_some_and(|c| c.action == order::CLEAR) {
            return Some(false);
        }
        if !run.loaded {
            let c = &run.spawn;
            if run.idle > 12. {
                return None;
            }
            if !self.put_driver(c.car.text()?, c.skill, c.offset, c.speed)? {
                s.phase = phase::LOADING;
                return Some(true);
            }
            run.loaded = true;
            run.idle = 0.;
        }
        if let Some(c) = cmd {
            run.idle = 0.;
            let t = self.traffic.as_mut()?;
            let index = t.racer_car_index(SLOT)?;
            t.set_nis_lights(
                index,
                match c.lights {
                    1 => Some((false, false)),
                    2 => Some((false, true)),
                    _ => None,
                },
            );
            run.prompt = (!c.title.text()?.is_empty()).then(|| {
                Prompt::text(c.title.text().unwrap_or_default().into(), c.line.text().unwrap_or_default().into())
            });
            match c.action {
                order::CRUISE | order::SPAWN => t.racer_mut(SLOT)?.set_cruise_speed(c.speed),
                order::START => {
                    run.previous = Some(std::mem::take(&mut self.guide));
                    run.leg = Some(self.road_leg(c.meters)?);
                }
                order::FINISH if run.leg.is_some() => {
                    s.phase = phase::SAVED;
                    if s.career != 0 && (c.cash > 0 || c.heat > 0.) {
                        let heat = (s.heat + c.heat).min(5.).max(s.heat);
                        let profiles = self.career.profiles.as_ref()?;
                        let result = self
                            .career
                            .handle
                            .with(|career| career.save_road_reward(profiles, c.cash, heat.min(5.)))?;
                        if let Err(e) = result {
                            log::warn!("open road: reward not saved: {e:#}");
                            return None;
                        }
                        if c.heat > 0. {
                            t.set_live_heat(heat);
                        }
                        s.heat = heat;
                    }
                    return Some(false);
                }
                _ => {}
            }
        }
        if run.idle > 3. {
            return None;
        }
        run.observe(self, s)?;
        if let Some(leg) = &run.leg
            && self.route_blip().is_none()
            && s.progress[0] < s.length - 80.
        {
            let target = space::to_render(leg.finish.centre.to_array()).truncate().to_array();
            self.route_to_within(Some(target), 250.);
        }
        Some(true)
    }
}

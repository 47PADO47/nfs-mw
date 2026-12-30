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

mod actor;
mod bends;
mod course;
mod progress;
mod recovery;
mod rolling;
mod settlement;
mod trace;
pub(super) use actor::Departure;
use course::Leg;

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

pub(in crate::scenes::world) struct Run {
    spawn: RoadOrder,
    loaded: bool,
    rating: f32,
    prompt: Option<Prompt>,
    accepted: bool,
    idle: f32,
    leg: Option<Leg>,
    previous: Option<Guide>,
    start: Option<RoadOrder>,
    roll: rolling::Roll,
    at_risk: bool,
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
        Self {
            spawn,
            rating: 1.,
            loaded: false,
            prompt: None,
            accepted: false,
            idle: 0.,
            leg: None,
            previous: None,
            start: None,
            roll: rolling::Roll::default(),
            at_risk: false,
        }
    }

    fn observe(&mut self, scene: &WorldScene, s: &mut RoadState) -> Option<()> {
        let t = scene.traffic.as_ref()?;
        let (_, pos, _) = t.racers().find(|r| r.0 == SLOT)?;
        let pose = pose(scene)?;
        let player = pose.position;
        s.ahead = (pos - player).dot(pose.forward);
        s.gap = player.distance(pos);
        s.position = BbVec3::from_array(space::to_render(pos.to_array()).to_array());
        s.accepted = u32::from(std::mem::take(&mut self.accepted));
        s.phase = phase::CRUISING;
        let Some(leg) = &mut self.leg else { return Some(()) };
        s.phase = phase::RUNNING;
        leg.observe(scene, s, [player, pos])
    }
}

impl WorldScene {
    pub(super) fn road_blip(&self) -> Option<crate::hud::MapBlip> {
        let run = self.race_mods.run.as_ref()?;
        if !run.loaded || run.spawn.marker_radius <= 0. {
            return None;
        }
        let traffic = self.traffic.as_ref()?;
        let (_, pos, _) = traffic.racers().find(|r| r.0 == SLOT)?;
        let at = space::to_render(pos.to_array());
        if run.leg.is_none() && self.players.lead()?.position().distance(at) > run.spawn.marker_radius {
            return None;
        }
        let mut mark = super::blips::racer_blip(at, traffic.racer_heading(SLOT));
        if run.leg.is_none() {
            mark.style = crate::hud::CHALLENGER;
        }
        Some(mark)
    }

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
        let Some(d) = self.players.lead().filter(|d| d.has_sim()) else {
            return false;
        };
        // Physics queues a reset for a later frame. Only a race already in
        // progress may keep its slot during that wait.
        if d.waiting_for_road().is_some() && !(running && d.pending_reset().is_some()) {
            return false;
        }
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

    /// The stock grid takes ownership of all race slots when the free-roam scene is replaced.
    pub(super) fn yield_to_grid(&mut self) {
        self.forfeit_road();
        self.clear_road_driver();
        if self.race_mods.departure.take().is_some()
            && let Some(t) = self.traffic.as_mut()
        {
            t.remove_racer(SLOT);
        }
    }

    fn release_driver(&mut self, run: Run) {
        if run.at_risk {
            self.career.handle.cancel_wager();
        }
        if run.roll.enabled {
            self.nis.end_countdown_audio();
        }
        if let Some(guide) = run.previous {
            self.guide = guide;
        }
        if run.loaded {
            self.send_driver_away(run.leg);
        }
    }

    pub(super) fn step_road(&mut self, dt: f32) {
        if self.leaving(dt) {
            let _ = road_feed::take();
            return road_feed::publish(RoadState { phase: phase::DEPARTING, ..Default::default() });
        }
        if !road_feed::subscribed() && self.race_mods.run.is_none() {
            return;
        }
        let running = self.race_mods.run.as_ref().is_some_and(|r| r.leg.is_some());
        if !self.on_road(running) {
            if running
                && (self.queued_race.is_some()
                    || self.garage_open
                    || self.traffic.as_ref().is_some_and(|t| t.is_busted()))
            {
                self.forfeit_road();
            }
            self.clear_road_driver();
            let _ = road_feed::take();
            return road_feed::publish(RoadState::default());
        }
        let cmd = road_feed::take();
        let mut state = RoadState {
            phase: phase::READY,
            dt,
            speed: self.players.lead().map_or(0., |d| d.speed().abs()),
            heat: self.traffic.as_ref().map_or(1., |t| t.vehicle_heat()),
            career: u32::from(self.career.handle.is_active()),
            ..Default::default()
        };
        if let Some((stage, cash)) = self.career.handle.with(|c| (c.stage(), c.cash())) {
            state.stage = u32::from(stage.clamp(1, 16));
            state.balance = cash;
        }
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
            if run.at_risk {
                self.pay_forfeit();
            }
            return Some(false);
        }
        if !run.loaded {
            if run.idle > 24. {
                return None;
            }
            if !self.put_driver(&run.spawn, run.idle, &mut run.rating)? {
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
                    let mut leg = self.road_leg(&c, run.rating)?;
                    leg.sample.strength = [c.catch_up, c.ease_off];
                    if c.stake > s.balance {
                        return None;
                    }
                    run.start = Some(c);
                    run.roll.enabled = c.countdown > 0.;
                    if !run.roll.enabled {
                        leg.trace = trace::Trace::open(self, &run.spawn, &c, leg.route.length);
                    }
                    self.guide.set_course(self.traffic.as_ref()?.road_graph().0, leg.route.clone())?;
                    run.leg = Some(leg);
                }
                order::DISPLAY => run.leg.as_mut()?.sample.strength = [c.catch_up, c.ease_off],
                order::FINISH if run.leg.is_some() => {
                    run.settle(self, s, c)?;
                    if let Some(trace) = run.leg.as_mut().and_then(|leg| leg.trace.as_mut()) {
                        trace.result(c.line.text().unwrap_or_default());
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
        if run.leg.is_some() {
            self.guide.follow_course(s.progress[0]);
            run.roll_update(self, s)?;
            run.arm(self, s)?;
        }
        Some(true)
    }
}

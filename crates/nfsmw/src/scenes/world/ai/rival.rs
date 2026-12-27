//! Single-player opponent pursuit, separate from the player's chase. See docs/specs/rival-pursuits.md.
use super::car::{AiCar, Role};
use super::traffic_events::{Sighting, starts_pursuit};
use super::{Focus, TrafficWorld};
use crate::scenes::world::drive::walls::Cast;
use blackbox_collision::CollisionWorld;
use blackbox_pursuit::busted::{BustInput, Busted, height_matches};
use blackbox_pursuit::sight;
use blackbox_roads::Body;
use blackbox_vehicle::performance::Performance;
use glam::Vec3;
use nfsmw_data::car::physics::SurfaceTable;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct RivalPursuit {
    active: Vec<usize>,
    /// Indices valid only during the current sight pass, in player-check order.
    pub(super) watchers: Vec<usize>,
    busted: BTreeSet<usize>,
    recent: BTreeMap<usize, f32>,
    chase: Option<Chase>,
}

struct Chase {
    id: usize,
    body: Body,
    heat: u32,
    performance: Performance,
    bust: Busted,
    unseen: f32,
    elapsed: f32,
    spawn: f32,
}

impl RivalPursuit {
    pub(super) fn has_opponents(&self) -> bool {
        !self.active.is_empty()
    }

    pub(super) fn target(&self) -> Option<Body> {
        self.chase.as_ref().map(|c| c.body)
    }

    pub(super) fn siren_chase(&self) -> Option<super::sirens::Chase> {
        let chase = self.chase.as_ref()?;
        Some(super::sirens::Chase {
            speech_phase: Some(blackbox_pursuit::siren::Phase::Running),
            on: true,
            heat: chase.heat,
            secs: chase.elapsed,
            unseen: chase.unseen,
            pressing: false,
        })
    }

    pub(super) fn level(&self) -> u32 {
        self.chase.as_ref().map_or(1, |c| c.heat)
    }

    pub(super) fn traffic_hit(&mut self, id: usize) {
        if self.active.contains(&id) {
            self.recent.insert(id, 1.0);
        }
    }
}

fn visible(car: &AiCar, target: Body, cast: Cast<'_>, heat: Option<u32>) -> bool {
    let pos = car.physics_position();
    let delta = target.position - pos;
    let dot = car.physics_forward().dot(delta.normalize_or_zero());
    let far = match heat {
        Some(level) => sight::out_of_range(level, delta.length(), dot),
        None => sight::patrol_out_of_range(delta.length(), dot),
    };
    let eye = Vec3::Y * 0.5;
    !far && super::collide::clear(cast, pos + eye, target.position + eye)
}

impl TrafficWorld {
    pub(in crate::scenes::world) fn race_opponents(&mut self, active: impl Iterator<Item = usize>) {
        self.rival.active.clear();
        self.rival.active.extend(active);
        if self.rival.chase.as_ref().is_some_and(|c| !self.rival.active.contains(&c.id)) {
            self.release_rival_units();
        }
    }

    pub(in crate::scenes::world) fn opponent_busted(&self, id: usize) -> bool {
        self.rival.busted.contains(&id)
    }

    pub(super) fn clear_rival_pursuit(&mut self) {
        self.rival = RivalPursuit::default();
        self.cars.retain(|c| !c.rival_unit);
    }

    /// The script dismisses the entire pursuit list, even if the player was never seen.
    pub(super) fn bail_rival_pursuit(&mut self) {
        if self.rival.chase.take().is_none() {
            return;
        }
        let cruise = self.search_cruise();
        for car in self.cars.iter_mut().filter(|car| car.rival_unit) {
            car.rival_unit = false;
            if car.is_live_police() && !car.start_flee(cruise, &self.network, &self.index) {
                // With no traffic lane to flee along, never redirect the car to the player.
                car.resume_patrol(cruise, &self.network, &self.index);
            }
        }
    }

    fn release_rival_units(&mut self) {
        self.rival.chase = None;
        self.limit_rival_units(0);
    }

    fn limit_rival_units(&mut self, keep: usize) {
        let cruise = self.patrol.as_ref().map_or_else(|| self.search_cruise(), |p| p.cruise);
        for car in self.cars.iter_mut().filter(|c| c.rival_unit && c.is_live_police()).skip(keep) {
            car.resume_patrol(cruise, &self.network, &self.index);
        }
    }

    fn acquire_rival(&mut self, cast: Cast<'_>) {
        let heat = (self.police.pursuit_context().event_heat.force_heat as u32).clamp(1, 10);
        let mut player = self.sighting(self.police.patrol_heat());
        player.seen = true;
        let priority = self.is_pursuing() || starts_pursuit(&self.events, &player);
        for &i in &self.rival.watchers {
            let cop = &self.cars[i];
            if cop.is_fleeing() || (priority && cop.sees_player()) {
                continue;
            }
            let Some(model) = self.cop_models.iter().find(|m| m.model.name.eq_ignore_ascii_case(&cop.name)) else {
                continue;
            };
            let target = self.cars.iter().find_map(|r| {
                let Role::Racer(racer) = &r.role else { return None };
                if racer.held
                    || racer.human.is_some()
                    || !self.rival.active.contains(&racer.id)
                    || self.rival.busted.contains(&racer.id)
                    || !r.sight_active()
                {
                    return None;
                }
                let body = r.avoidable();
                let sight = Sighting {
                    player_speed: body.velocity.length(),
                    heat,
                    seen: true,
                    recent_hit: self.rival.recent.contains_key(&racer.id),
                    has_911: false,
                };
                (starts_pursuit(&self.events, &sight) && visible(cop, body, cast, None)).then_some((
                    racer.id,
                    body,
                    racer.player,
                ))
            });
            let Some((id, body, performance)) = target else { continue };
            if self.cars[i].join_pursuit(model.car, performance, &self.network, &self.index) {
                self.cars[i].rival_unit = true;
                self.rival.chase = Some(Chase {
                    id,
                    body,
                    heat,
                    performance,
                    bust: Busted::default(),
                    unseen: 0.0,
                    elapsed: 0.0,
                    spawn: 0.0,
                });
                log::info!("police: pursuit of opponent {id} at heat {heat}");
            }
            break;
        }
    }

    pub(super) fn watch_rivals(&mut self, dt: f32, cast: Cast<'_>) {
        if self.rival.active.is_empty() {
            return;
        }
        self.rival.recent.retain(|_, t| {
            *t -= dt;
            *t > 0.0
        });
        if self.world_moment || !self.police.can_begin() {
            return;
        }
        if self.rival.chase.is_none()
            && !self.rival.watchers.is_empty()
            && self.cops.active_cops_allowed()
            && !self.cops.new_pursuits_suppressed()
        {
            self.acquire_rival(cast);
        }
        if self.rival.chase.is_some() && self.pursuit.is_some() {
            self.limit_rival_units(2);
        }
        let Some(chase) = self.rival.chase.as_mut() else { return };
        let Some(target) = self.cars.iter().find(|r| r.racer_id() == Some(chase.id)) else {
            self.release_rival_units();
            return;
        };
        let body = target.avoidable();
        let tuning = self.police.bust_tuning();
        let mut distance = f32::INFINITY;
        let mut seen = false;
        chase.elapsed += dt;
        chase.spawn -= dt;
        for car in self.cars.iter().filter(|c| c.rival_unit && c.is_live_police() && c.sight_active()) {
            let delta = body.position - car.physics_position();
            if height_matches(delta.y, tuning.height_gate) {
                distance = distance.min(delta.x.hypot(delta.z));
            }
            seen |= visible(car, body, cast, Some(chase.heat));
        }
        if seen {
            chase.body = body;
            chase.unseen = 0.0;
        } else {
            chase.unseen += dt;
        }
        let input = BustInput::new(distance, seen, body.velocity.length(), self.police.bust_speed(chase.heat));
        if chase.bust.update(dt, &input, &tuning) {
            self.rival.busted.insert(chase.id);
            log::info!("police: busted opponent {}", chase.id);
            self.release_rival_units();
            return;
        }
        if chase.unseen >= blackbox_pursuit::cooldown::TUNING.grace {
            self.release_rival_units();
        }
    }

    pub(super) fn reinforce_rival(&mut self, focus: Focus, collision: &CollisionWorld, surfaces: &SurfaceTable) {
        let Some(chase) = self.rival.chase.as_ref() else { return };
        if chase.spawn > 0.0
            || chase.unseen > 0.0
            || self.world_moment
            || self.cops.new_pursuits_suppressed()
            || !self.budget_has_room()
            || !self.vehicle_budget_has_room(focus)
        {
            return;
        }
        let Some(row) = self.patrol.as_ref().and_then(|p| p.levels.get(chase.heat as usize - 1)) else { return };
        let cap = if self.pursuit.is_some() { 2 } else { 3 };
        let count = self.cars.iter().filter(|c| c.rival_unit && c.is_live_police()).count();
        let wanted = row.cops.iter().map(|c| c.count as usize).sum::<usize>().min(cap);
        if count >= wanted {
            return;
        }
        let Some(name) = row.cops.iter().find(|c| c.count > 0 && self.has_cop_model(&c.name)).map(|c| c.name.clone())
        else {
            return;
        };
        if self.place_rival_cop(&name, chase.body, chase.performance, collision, surfaces)
            && let Some(chase) = self.rival.chase.as_mut()
        {
            chase.spawn = 1.0;
        }
    }
}

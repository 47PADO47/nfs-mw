//! Vehicle contacts and ordered moving traffic audio snapshots.

use blackbox_pursuit::rules::HIT_AND_RUN_CLOSING;
use blackbox_pursuit::sight;
use glam::Vec3;

use super::TrafficWorld;
use super::population::view_distance;

use crate::audio::traffic::{TrafficFrame, TrafficSound};
use crate::scenes::world::drive::walls::Cast;
use crate::scenes::world::drive::{CarSim, PairContact};

/// Eye height of a cop and of the player, in metres above the body's centre.
const EYE: Vec3 = Vec3::new(0.0, 0.5, 0.0);
/// A hit this close to the far end is the target itself, not an obstacle.
const SIGHT_SLACK: f32 = 0.05;

/// One body that can be hit: a car or the trailer it tows.
struct Part<'a> {
    /// Index of the car it belongs to.
    owner: usize,
    /// Its car has a hitched trailer: the car and the trailer never collide with each other.
    coupled: bool,
    /// The class of its car's driver, as the crash gate reads it.
    class: DriverClass,
    sim: &'a mut CarSim,
}

/// The driver of a car, as the crash gate reads it (`ai-traffic-obstacles.md` section 5.1): the player is `Human`
/// (class 0), a car cruising the streets is `Traffic` (class 1), and a cop is `Cop` (class 2): a chasing cop, a patrol
/// car or a roadblock car, and a race opponent is `Racer` (class 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DriverClass {
    Human,
    Traffic,
    Cop,
    Racer,
}

/// A hit, remembered until the cars can be told: the car, the impulse (N s), where it touched (physics space), whether
/// the player did it, how far the car is from the nearest player's view (metres), and the class and speed (m/s) of the party that hit
/// it.
pub(super) struct Hit {
    owner: usize,
    impulse: f32,
    damage: crate::scenes::world::events::DamageHit,
    by_player: bool,
    from_view: f32,
    striker: DriverClass,
    speed: f32,
    /// How the two cars met, for the police radio.
    contact: PairContact,
}

/// A close pass of the player past a traffic car: the car, the distance between their centres (m) and how fast the
/// two are closing (m/s, the difference of their velocities).
pub(super) struct Pass {
    owner: usize,
    distance: f32,
    relative_speed: f32,
}

/// What the player drove into since the police last read it: a cop for the first time (an assault), a traffic car, or a
/// prop (a breakable).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Strikes {
    pub cop: bool,
    pub traffic: bool,
    pub property: bool,
}

/// Whether the bounding spheres of two bodies touch, a cheap test before the box test.
pub(super) fn near(a: &CarSim, b: &CarSim) -> bool {
    if !a.is_finite() || !b.is_finite() {
        return false;
    }
    a.body().position.distance(b.body().position) < a.collision_sweep_radius() + b.collision_sweep_radius()
}

fn planar_relative_speed(a: Vec3, b: Vec3) -> f32 {
    let velocity = a - b;
    velocity.x.hypot(velocity.z)
}

impl TrafficWorld {
    /// Lets the cars hit each other and the player's car (`player`). A tractor and the trailer hitched to it do
    /// not hit each other; a trailer that came loose is a body like any other. Also decides the sounds of the step:
    /// an authored whoosh for a close pass. Autonomous horns belong to the audio producer.
    #[cfg(test)]
    pub fn collide(&mut self, mut player: Option<&mut CarSim>) {
        self.collide_pairs(player.as_deref_mut());
        self.observe_completed_step(player);
    }

    /// Shared pair pass. Completed world and wheel observations belong to `observe_completed_step`.
    pub fn collide_pairs(&mut self, mut player: Option<&mut CarSim>) {
        self.touches.clear();
        self.hit_timer = (self.hit_timer - self.step_delta).max(0.0);
        for car in &mut self.cars {
            car.tick_quiet();
        }
        let events = self.events;
        let focus = player.as_deref().map(|p| p.body().position);
        // The crash gate measures from the nearest player's view, not from this machine's camera alone (`session_rules.rs`).
        let view = self.damage_view.or(focus);
        let eyes: Vec<Vec3> = self.guest_eyes().collect();
        let far = |sim: &CarSim| view_distance(view, &eyes, sim.body().position);
        let mut parts: Vec<Part<'_>> = Vec::new();
        for (owner, car) in self.cars.iter_mut().enumerate() {
            let coupled = car.is_coupled();
            let class = car.driver_class();
            let (tractor, trailer) = car.sims_mut();
            parts.push(Part { owner, coupled, class, sim: tractor });
            if let Some(sim) = trailer {
                parts.push(Part { owner, coupled, class, sim });
            }
        }
        let mut hits = std::mem::take(&mut self.hits);
        hits.clear();
        let mut passes = std::mem::take(&mut self.passes);
        passes.clear();
        // The traffic cars the player hit this step and how fast they closed: the free-roam 911 counts the hard ones.
        let mut traffic_hits: Vec<(usize, f32)> = Vec::new();
        // Every pair that touched, by car index (`None` is the player), with its closing speed: a server's contact
        // events (`touches.rs`).
        let mut touched: Vec<(Option<usize>, usize, f32)> = Vec::new();
        for i in 0..parts.len() {
            let (head, tail) = parts.split_at_mut(i + 1);
            let part = &mut head[i];
            // A body whose state already went bad must not push the player's car into a bad state too.
            if !part.sim.is_finite() {
                continue;
            }
            if let Some(player) = player.as_deref_mut() {
                // A pass is judged on the centres, which can be further apart than the bounding spheres touch.
                let distance = player.body().position.distance(part.sim.body().position);
                let player_speed = player.body().linear_velocity.length();
                let closing = (player.body().linear_velocity - part.sim.body().linear_velocity).length();
                let owner = part.owner;
                let collided = near(player, part.sim)
                    && player.collide_road_with_each(part.sim, |hit, _, target| {
                        hits.push(Hit {
                            owner,
                            impulse: hit.impulse,
                            damage: hit.damage[1],
                            by_player: true,
                            from_view: far(target),
                            striker: DriverClass::Human,
                            speed: player_speed,
                            contact: hit.pair,
                        });
                    });
                if collided {
                    touched.push((None, owner, closing));
                }
                if collided && part.class == DriverClass::Traffic {
                    traffic_hits.push((owner, closing));
                }
                if !collided && distance < events.near_miss_distance {
                    passes.push(Pass {
                        owner,
                        distance,
                        relative_speed: planar_relative_speed(
                            player.body().linear_velocity,
                            part.sim.body().linear_velocity,
                        ),
                    });
                }
            }
            for other in tail {
                if part.coupled && part.owner == other.owner {
                    continue;
                }
                if !near(part.sim, other.sim) {
                    continue;
                }
                let speed_a = part.sim.body().linear_velocity.length();
                let speed_b = other.sim.body().linear_velocity.length();
                let (owner_a, owner_b, class_a, class_b) = (part.owner, other.owner, part.class, other.class);
                let closing = (part.sim.body().linear_velocity - other.sim.body().linear_velocity).length();
                let collided = part.sim.collide_road_with_each(other.sim, |hit, a, b| {
                    hits.push(Hit {
                        owner: owner_a,
                        impulse: hit.impulse,
                        damage: hit.damage[0],
                        by_player: false,
                        from_view: far(a),
                        striker: class_b,
                        speed: speed_b,
                        contact: hit.pair,
                    });
                    hits.push(Hit {
                        owner: owner_b,
                        impulse: hit.impulse,
                        damage: hit.damage[1],
                        by_player: false,
                        from_view: far(b),
                        striker: class_a,
                        speed: speed_a,
                        contact: hit.pair,
                    });
                });
                if collided && owner_a != owner_b {
                    touched.push((Some(owner_a), owner_b, closing));
                }
            }
        }
        drop(parts);
        self.note_touches(&touched);
        self.note_traffic_hits(&traffic_hits);
        let traffic_impacts: Vec<u32> = hits
            .iter()
            .filter(|hit| {
                hit.by_player
                    && self.cars[hit.owner].driver_class() == DriverClass::Traffic
                    && hit.contact.closing > HIT_AND_RUN_CLOSING
                    && hit.contact.first_caused()
            })
            .map(|hit| self.cars[hit.owner].key())
            .collect();
        if !traffic_impacts.is_empty() {
            self.hit_timer = events.hit_memory;
            self.strikes.traffic = true;
        }
        self.police.traffic_impacts(traffic_impacts);
        self.player_hits.tick(self.step_delta);
        self.player_hits.note(traffic_hits.iter().map(|&(owner, _)| owner));
        for hit in hits.drain(..) {
            self.note_pair_hit(hit.owner, hit.by_player, hit.striker, &hit.contact);
            if hit.striker == DriverClass::Traffic
                && hit.damage.closing_speed > HIT_AND_RUN_CLOSING
                && let Some(id) = self.cars[hit.owner].racer_id()
            {
                self.rival.traffic_hit(id);
            }
            let player_caused = hit.by_player && hit.contact.first_caused();
            if hit.by_player {
                self.note_cop_contact(hit.owner, hit.damage.closing_speed, player_caused);
            }
            let meant = player_caused && hit.contact.closing > HIT_AND_RUN_CLOSING;
            let first_damage = self.cars[hit.owner].on_hit(
                hit.impulse,
                hit.by_player,
                hit.striker,
                hit.speed,
                hit.damage,
                hit.from_view,
            );
            self.strikes.cop |= first_damage && meant;
        }
        self.hits = hits;
        for pass in passes.drain(..) {
            self.note_pass(pass.owner, pass.relative_speed);
            let car = &mut self.cars[pass.owner];
            if pass.relative_speed > 10.0 && pass.distance < 10.0 && car.ready() {
                self.near_misses = self.near_misses.wrapping_add(1);
                car.sounded(events.cooldown);
                self.sounds.push(TrafficSound::NearMiss {
                    emitter: car.audio_emitter().id,
                    relative_speed: pass.relative_speed,
                });
            }
        }
        self.passes = passes;
    }

    /// A pursuit receives only the first damage mark, and only if it exists at the instant of contact.
    pub(super) fn note_cop_contact(&mut self, owner: usize, closing: f32, player_caused: bool) {
        let car = &mut self.cars[owner];
        if !car.note_player_contact(closing, player_caused) {
            return;
        }
        if !(car.is_cop() || car.is_roadblock()) || !self.police.stats_accumulate() {
            return;
        }
        let Some(pursuit) = &mut self.pursuit else { return };
        pursuit.damaged.insert(car.audio_emitter().id);
        if let Some(group) = car.roadblock_group() {
            self.roadblocks.note_damaged_car(group);
        }
    }

    /// Observe completed contacts and wheel state once, after body response and articulation.
    /// Pair damage and causality retain the snapshots captured by `collide` before each impulse.
    pub fn observe_completed_step(&mut self, mut player: Option<&mut CarSim>) {
        if let Some(player) = player.as_deref_mut() {
            self.strikes.property |= player.take_prop_struck();
            let smacked = player.take_smacked();
            self.note_smacked(&smacked);
            self.spike_player(player);
            self.watch_player(player);
        }
        if let Some(player) = player.as_deref() {
            let body = player.body();
            use crate::scenes::world::space;
            self.sounds.push(TrafficSound::Frame(TrafficFrame {
                dt: self.step_delta,
                listener_position: space::to_render(body.position.to_array()),
                listener_forward: space::to_render((body.orientation * Vec3::Z).to_array()),
                listener_velocity: space::to_render(body.linear_velocity.to_array()),
                emitters: self.cars.iter().filter(|car| !car.is_racer()).map(|car| car.audio_emitter()).collect(),
                racers: self.cars.iter().filter_map(|car| car.racer_emitter()).collect(),
            }));
        }
        self.player_speed = player.as_deref().map_or(0.0, |p| p.body().linear_velocity.length());
        self.player_position = player.as_deref().map(|p| p.body().position);
    }

    /// What the player struck since the last call: a cop for the first time, or a prop. The police read it once a tick.
    pub fn take_strikes(&mut self) -> Strikes {
        std::mem::take(&mut self.strikes)
    }

    /// In races with opponents each patrol checks both players and rivals on its own staggered task.
    /// The pursuit receives the minimum active unit's observation age, not a repeatedly refreshed held boolean.
    pub fn update_sight(&mut self, dt: f32, cast: Cast<'_>) {
        if !(dt > 0.0 && dt.is_finite()) {
            return;
        }
        self.sight_clock += dt;
        let patrol_due = self.sight_clock >= sight::TEST_PERIOD;
        if patrol_due {
            self.sight_clock = self.sight_clock.rem_euclid(sight::TEST_PERIOD);
        }
        let Some(player) = self.player_position else {
            self.seen_by_cops = false;
            for car in &mut self.cars {
                car.forget_sight_target();
            }
            self.police.set_ground_sight_age(f32::INFINITY);
            return;
        };
        let level = self.police.patrol_heat();
        let hidden = self.hidden_from_cars();
        let eye = player + EYE;
        // A roadblock car does not look for the player: the roadblock sees it within 60 m (`roadblock/director.rs`).
        let roadblock_sees = !hidden && self.roadblocks.sees_player();
        let pursuit_sight_allowed = self.police.sight_allowed();
        let pursuing = self.pursuit.is_some();
        let racing = self.rival.has_opponents();
        self.rival.watchers.clear();
        let mut seen = roadblock_sees;
        let mut observation_age = match roadblock_sees {
            true => 0.0,
            false => f32::INFINITY,
        };
        for (index, car) in self.cars.iter_mut().enumerate() {
            if !car.is_live_police() || car.is_roadblock() || car.rival_unit {
                continue;
            }
            if !car.sight_active() {
                continue;
            }
            let test = |car: &mut super::car::AiCar, pursuit: bool| {
                let cop = car.physics_position();
                let to_player = (player - cop).try_normalize().unwrap_or(Vec3::ZERO);
                let facing = car.physics_forward().dot(to_player);
                let distance = cop.distance(player);
                let out_of_range = match pursuit {
                    true => self.police.pursuit_out_of_range(level, distance, facing),
                    false => sight::patrol_out_of_range(distance, facing),
                };
                let visible = !out_of_range && (!pursuit || pursuit_sight_allowed) && clear(cast, cop + EYE, eye);
                car.test_target_sight(hidden, visible)
            };
            // A cop sent away still belongs to the chase and keeps its target, so it keeps looking: a sighting brings the
            // chase back (`AIVehiclePursuit::Update` has no flee check; `ai-pursuit-cops.md` section 5).
            if car.is_cop() && pursuing {
                while let Some(ray_due) = car.next_sight_task() {
                    if ray_due {
                        test(car, true);
                    }
                }
                observation_age = observation_age.min(car.sight_age());
                seen |= car.sees_player();
                continue;
            }
            let check = if racing { car.sight_task_pending() } else { patrol_due };
            car.forget_sight_target();
            if !car.is_patrol() {
                continue;
            }
            if check {
                test(car, false);
                if racing {
                    self.rival.watchers.push(index);
                }
            }
            seen |= car.sees_player();
        }
        self.seen_by_cops = seen;
        self.police.set_ground_sight_age(observation_age);
        self.watch_rivals(dt, cast);
    }
}

/// Whether the segment from `from` to `to` is free: no solid hit before its end (physics space).
pub(super) fn clear(cast: Cast<'_>, from: Vec3, to: Vec3) -> bool {
    match cast(from, to) {
        None => true,
        Some(hit) => hit.point.distance(from) >= from.distance(to) - SIGHT_SLACK,
    }
}

#[cfg(test)]
mod sight_tests {
    use super::*;
    use crate::scenes::world::drive::walls::Hit;

    fn hit_at(point: Vec3) -> Hit {
        Hit { point, normal: Vec3::Y, prop: None, info: None }
    }

    #[test]
    fn an_open_line_is_clear() {
        let open = |_: Vec3, _: Vec3| None;
        assert!(clear(&open, Vec3::ZERO, Vec3::new(100.0, 0.0, 0.0)));
    }

    #[test]
    fn a_wall_between_the_eyes_blocks_the_sight() {
        let wall = |_: Vec3, _: Vec3| Some(hit_at(Vec3::new(40.0, 0.5, 0.0)));
        assert!(!clear(&wall, Vec3::new(0.0, 0.5, 0.0), Vec3::new(100.0, 0.5, 0.0)));
    }

    #[test]
    fn a_hit_at_the_target_does_not_block_it() {
        let target = Vec3::new(100.0, 0.5, 0.0);
        let at_target = |_: Vec3, _: Vec3| Some(hit_at(target));
        assert!(clear(&at_target, Vec3::new(0.0, 0.5, 0.0), target));
    }
}

#[cfg(test)]
mod tests;

impl TrafficWorld {
    pub(in crate::scenes::world) fn take_impact_effects(
        &mut self,
    ) -> Vec<crate::scenes::world::impact_effects::Contact> {
        let mut out = Vec::new();
        for car in &mut self.cars {
            let (tractor, trailer) = car.sims_mut();
            tractor.drain_impact_effects_into(&mut out);
            if let Some(trailer) = trailer {
                trailer.drain_impact_effects_into(&mut out);
            }
        }
        out
    }
}

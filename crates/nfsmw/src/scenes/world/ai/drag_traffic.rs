//! Scripted drag traffic. The event places traffic independently of ambient density.
//! See docs/specs/drag-traffic.md.
use blackbox_collision::CollisionWorld;
use blackbox_race::Gate;
use blackbox_roads::{RandomSource, RoadNav};
use blackbox_vehicle::rigid_body::RigidBody;
use glam::Vec3;
use nfsmw_data::car::physics::SurfaceTable;
use nfsmw_data::gameplay::{PlaneTrigger, TrafficTrigger, TrafficZone, world_heading};

use super::{
    ModelState, TrafficWorld,
    car::{AiCar, Role, Start},
    traffic::Cruise,
};
use crate::scenes::world::{StateHasher, drive::WorldGround, road::Spawn, space};

/// Sweep the lead body over one tick. Plane triggers are road-width slabs as in race/wrong_way.
#[derive(Clone, Copy)]
struct Sweep {
    from: Vec3,
    to: Vec3,
    radius: f32,
    reach: f32,
}

impl Sweep {
    fn touches(self, plane: &PlaneTrigger) -> bool {
        let mut gate = Gate::new(plane.position, world_heading(plane.heading_deg), Vec3::Y, [1.0, plane.width, 100.0]);
        gate.half += Vec3::splat(self.radius);
        gate.touches(self.from, self.to)
    }

    fn enters(self, marker: &TrafficTrigger) -> bool {
        match &marker.zone {
            TrafficZone::Sphere(radius) => {
                self.to.distance_squared(marker.at.position) <= (self.reach + radius).powi(2)
            }
            TrafficZone::Crossing(pair) => self.touches(&pair[0]),
        }
    }
}

#[derive(Default)]
pub(super) struct Plan {
    markers: Vec<TrafficTrigger>,
    characters: Vec<usize>,
    fired: Vec<bool>,
    next: usize,
    /// Marker index and stable entity. A despawned rig cannot stop a later occupant of its slot.
    stopping: Vec<(usize, u32)>,
}

impl Plan {
    fn new(markers: &[TrafficTrigger], shuffle: bool, rng: &mut impl RandomSource) -> Self {
        let mut characters: Vec<_> = (0..markers.len()).filter(|&idx| markers[idx].random).collect();
        if shuffle {
            for i in (1..characters.len()).rev() {
                characters.swap(i, rng.index(i + 1));
            }
        }
        Self { markers: markers.to_vec(), characters, fired: vec![false; markers.len()], next: 0, stopping: Vec::new() }
    }

    /// Character order is independent of which marker the player reaches first.
    fn enter(&mut self, index: usize, sweep: Sweep) -> Option<(&TrafficTrigger, &str)> {
        let marker = &self.markers[index];
        if self.fired[index] || !sweep.enters(marker) {
            return None;
        }
        self.fired[index] = true;
        let which = if marker.random {
            let which = self.characters[self.next];
            self.next = (self.next + 1) % self.characters.len();
            which
        } else {
            index
        };
        Some((marker, &self.markers[which].model))
    }

    pub(super) fn hash_into(&self, hash: &mut StateHasher) {
        hash.u64(self.markers.len() as u64);
        for (marker, &used) in self.markers.iter().zip(&self.fired) {
            hash.u32(marker.key);
            hash.bool(used);
        }
        hash.u64(self.stopping.len() as u64);
        for &(idx, id) in &self.stopping {
            hash.u64(idx as u64);
            hash.u32(id);
        }
        hash.u64(self.next as u64);
        for &idx in &self.characters {
            hash.u64(idx as u64);
        }
    }
}

impl TrafficWorld {
    pub(in crate::scenes::world) fn prepare_drag_traffic(&mut self, markers: &[TrafficTrigger], shuffle: bool) {
        for marker in markers {
            self.request_traffic_model(&marker.model);
        }
        self.drag_traffic = Plan::new(markers, shuffle, &mut self.rng.population);
    }

    /// Reproduce a captured draw without replacing any trigger, path, vehicle physics or decision.
    #[cfg(test)]
    pub(super) fn replay_drag_characters(&mut self, names: &[String]) {
        let plan = &mut self.drag_traffic;
        for (i, name) in names.iter().enumerate() {
            let at = plan.characters[i..]
                .iter()
                .position(|&id| plan.markers[id].model.eq_ignore_ascii_case(name))
                .expect("recorded character must be left in the installed pool");
            plan.characters.swap(i, i + at);
        }
    }

    pub(in crate::scenes::world) fn drag_models_ready(&self) -> bool {
        self.drag_traffic.markers.iter().all(|t| self.racer_model_state(&t.model) != ModelState::Pending)
    }

    pub(in crate::scenes::world) fn check_drag_triggers(
        &mut self,
        player: &RigidBody,
        dt: f32,
        collision: &CollisionWorld,
        surfaces: &SurfaceTable,
    ) {
        if self.extra_traffic_off || self.drag_traffic.markers.is_empty() {
            return;
        }
        let motion = player.linear_velocity * dt;
        let radius = player.radius();
        let sweep =
            Sweep { from: player.position, to: player.position + motion, radius, reach: radius + motion.length() };
        let mut plan = std::mem::take(&mut self.drag_traffic);
        for i in 0..plan.markers.len() {
            if let Some((marker, model)) = plan.enter(i, sweep) {
                let ground = WorldGround { collision, surfaces };
                if !self.spawn_drag_car(marker, model, &ground) {
                    log::warn!("drag: could not place {model} at traffic trigger {:#x}", marker.key);
                } else if matches!(marker.zone, TrafficZone::Crossing(_)) {
                    plan.stopping.push((i, self.next_entity));
                }
            }
        }
        plan.stopping.retain(|&(idx, id)| {
            let TrafficZone::Crossing(pair) = &plan.markers[idx].zone else {
                return false;
            };
            if !sweep.touches(&pair[1]) {
                return true;
            }
            if let Some(car) = self.cars.iter_mut().find(|car| car.key() == id) {
                car.stop_drag_traffic();
            }
            false
        });
        self.drag_traffic = plan;
    }

    fn spawn_drag_car(&mut self, marker: &TrafficTrigger, name: &str, ground: &WorldGround<'_>) -> bool {
        let Some(model) = self.models.iter().find(|m| m.name.eq_ignore_ascii_case(name)) else { return false };
        let position = marker.at.position;
        let heading = world_heading(marker.at.heading_deg);
        let mut nav = RoadNav::traffic();
        if !nav.init_at_point(&self.network, &self.index, position, heading, false) {
            return false;
        }
        nav.half_width = model.physics.spec.dimension.x;
        nav.enable_trail(&self.network);
        let aim = (marker.target - position).normalize_or_zero();
        let advance = 30.0 - super::traffic::cursor_ahead(&nav, position);
        if advance > 0.0 {
            nav.advance_with_lookahead(&self.network, advance, aim, 30.0, &mut self.rng.population);
        }
        let speed = marker.speed_mps;
        let cruise = Cruise { scripted_target: Some(marker.target), ..Cruise::traffic(speed, speed) };
        let start = Start { stagger: 0, speed, cruise, patrol: false };
        // Some authored markers are below the road. Prefer a nearby face over an overhead bridge.
        let face = |top| {
            crate::scenes::world::drive::drivable_ground_below(
                ground.collision,
                position.x,
                position.z,
                position.y + top,
                position.y - 2.0,
            )
        };
        let at = face(2.0).or_else(|| face(1000.0)).map_or(position, |hit| position.with_y(hit.point[1]));
        let spawn = Spawn { position: space::to_render(at.to_array()), heading: marker.at.heading_deg.to_radians() };
        let Some(car) = AiCar::place(model, Role::Traffic, nav, spawn, start, ground) else { return false };
        log::debug!("drag: {name} at trigger {:#x}, {speed} m/s", marker.key);
        self.admit(car);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blackbox_roads::SplitMix;
    use nfsmw_data::gameplay::Placement;

    fn probe(at: Vec3, radius: f32) -> Sweep {
        Sweep { from: at, to: at, radius, reach: radius }
    }

    fn point(key: u32, random: bool) -> TrafficTrigger {
        TrafficTrigger {
            key,
            at: Placement { position: Vec3::ZERO, heading_deg: 0.0 },
            target: Vec3::X,
            zone: TrafficZone::Sphere(30.0),
            speed_mps: 8.0,
            model: key.to_string(),
            random,
        }
    }

    #[test]
    fn crossing_uses_the_players_two_planes_instead_of_the_spawn_sphere() {
        let mut marker = point(42, false);
        marker.at.position = Vec3::X * 200.0;
        let plane = |z| PlaneTrigger {
            key: 1,
            name: String::new(),
            position: Vec3::Z * z,
            heading_deg: 0.0,
            width: 30.0,
            resets_player: false,
        };
        marker.zone = TrafficZone::Crossing(Box::new([plane(0.0), plane(60.0)]));
        let mut plan = Plan::new(&[marker], false, &mut SplitMix(1));
        assert!(plan.enter(0, probe(Vec3::X * 200.0, 2.0)).is_none());
        let sweep = Sweep { from: -Vec3::Z * 5.0, to: Vec3::Z * 5.0, radius: 2.0, reach: 12.0 };
        let (truck, _) = plan.enter(0, sweep).unwrap();
        let TrafficZone::Crossing(pair) = &truck.zone else { unreachable!() };
        assert!(!sweep.touches(&pair[1]));
        assert!(probe(Vec3::Z * 58.0, 2.0).touches(&pair[1]));
        assert!(plan.enter(0, sweep).is_none());
        assert_eq!(plan.next, 0);
    }

    #[test]
    fn only_a_first_entry_consumes_a_random_character_and_fixed_triggers_keep_their_own() {
        let markers = [point(1, true), point(2, false), point(3, true)];
        let mut plan = Plan::new(&markers, false, &mut SplitMix(1));
        assert!(plan.enter(2, probe(Vec3::Z * 32.1, 2.0)).is_none());
        let (trigger, model) = plan.enter(2, probe(Vec3::Z * 31.9, 2.0)).unwrap();
        assert_eq!((trigger.key, model), (3, "1"));
        assert!(plan.enter(2, probe(Vec3::ZERO, 2.0)).is_none());
        assert_eq!(plan.enter(1, probe(Vec3::ZERO, 2.0)).unwrap().1, "2");
        assert_eq!(plan.enter(0, probe(Vec3::ZERO, 2.0)).unwrap().1, "3");
        assert_eq!(plan.next, 0);
    }

    #[test]
    fn the_offline_shuffle_preserves_duplicate_models_and_never_uses_a_fixed_car() {
        let markers = [point(1, true), point(1, true), point(3, false), point(4, true)];
        let mut rng = SplitMix(12);
        let mut plan = Plan::new(&markers, true, &mut rng);
        let mut selected: Vec<_> =
            [0, 1, 3].map(|i| plan.enter(i, probe(Vec3::ZERO, 0.0)).unwrap().1.to_owned()).to_vec();
        selected.sort();
        assert_eq!(selected, ["1", "1", "4"]);
        let restart = Plan::new(&markers, true, &mut rng);
        assert!(restart.fired.iter().all(|&f| !f));
    }
}

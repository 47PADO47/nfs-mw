//! The racers of a race, in the traffic world: their models, placing them on the grid and what the race reads of them.
//! Specs: `docs/specs/ai-racers.md`, `docs/specs/ai-racers-route.md`.

use blackbox_collision::CollisionWorld;
use blackbox_roads::{LaneType, NavKind, RoadNav, SegmentFilter};
use blackbox_vehicle::performance::Performance;
use glam::Vec3;
use nfsmw_data::car::physics::{CarPhysics, SurfaceTable, measured};
use nfsmw_data::pursuit::AiVehicle;

use super::TrafficWorld;
use super::car::{AiCar, Role, Start};
use super::racer::RacerState;
use super::traffic::Cruise;
use crate::scenes::world::drive::WorldGround;
use crate::scenes::world::road::Spawn;
use crate::scenes::world::space;

/// Where a racer's model stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelState {
    Loaded,
    Pending,
    Failed,
}

/// Everything a racer is created from.
pub struct RacerSpawn {
    /// The racer's index in the race.
    pub id: usize,
    /// The `pvehicle` name of its car.
    pub model: String,
    /// Per-racer hardware; shared traffic models retain their original equipment.
    pub physics: Option<CarPhysics>,
    /// The grid slot in render space and its heading (radians from +X).
    pub spawn: Spawn,
    pub ai: AiVehicle,
    /// The player's car, for matching: its performance and its nitrous.
    pub player: Performance,
    pub player_nitrous: blackbox_driver::NitrousHardware,
    /// Match weights for top speed, grip and acceleration respectively.
    pub bias: [f32; 3],
    pub base_skill: f32,
    /// The start speed, m/s (a rolling start).
    pub speed: f32,
    /// Held on the grid until GO.
    pub held: bool,
    /// A person drives this racer (split screen): `Some(automatic gearbox)`.
    pub person: Option<bool>,
}

/// What one racer's driver and car did in the last step (`AiCar::race_driving`), for the race trace.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RaceDriving {
    /// The pedals and the steering the car stepped with: 0 to 1, and -1 to 1 positive to the right.
    pub throttle: f32,
    pub brake: f32,
    pub steering: f32,
    /// -1 reverse, 0 neutral, 1 and up the forward gears.
    pub gear: i32,
    pub rpm: f32,
    pub drive_torque: f32,
    pub wheels_on_ground: u32,
    /// The speed the driver is asked for, m/s: its think's, or the recovery speed while it reverses.
    pub target_speed: f32,
    /// The character's skill, the catch-up offset added to it this tick, and the skill the driver uses (the sum, in 0..1).
    pub base_skill: f32,
    pub catch_up: f32,
    pub skill: f32,
    /// The catch-up force budget (`RacerState::cheat`): it scales the engine, drag and downforce of the car.
    pub catch_up_force: f32,
    /// The racer moves on its off-world stand-in, not by physics: the controls are those of its last physics step.
    pub stand_in: bool,
    /// The car's nitrous is burning.
    pub nitrous: bool,
}

impl TrafficWorld {
    /// Asks for the racer's model (a `pvehicle` name) unless it is loaded or already asked for.
    pub fn request_racer_model(&mut self, name: &str) {
        if self.racer_model_state(name) == ModelState::Pending {
            self.request_traffic_model(name);
        }
    }

    /// Whether the racer's model is loaded, still loading, or failed to load.
    pub fn racer_model_state(&self, name: &str) -> ModelState {
        let lower = name.to_ascii_lowercase();
        if self.models.iter().any(|m| m.name.eq_ignore_ascii_case(name)) {
            return ModelState::Loaded;
        }
        match self.failed.contains(&lower) {
            true => ModelState::Failed,
            false => ModelState::Pending,
        }
    }

    /// Takes every racer out of the world.
    pub fn clear_racers(&mut self) {
        self.clear_rival_pursuit();
        self.cars.retain(|car| !car.is_racer() && !car.is_drag_traffic());
        self.drag_traffic = Default::default();
    }

    /// Puts a racer on the grid. `false` when its model is not loaded or the ground or road is missing there.
    pub fn spawn_racer(&mut self, spec: &RacerSpawn, collision: &CollisionWorld, surfaces: &SurfaceTable) -> bool {
        let Some(model) = self.models.iter().find(|m| m.name.eq_ignore_ascii_case(&spec.model)) else { return false };
        let configured =
            spec.physics.as_ref().map(|physics| super::TrafficModel { physics: physics.clone(), ..model.clone() });
        let model = configured.as_ref().unwrap_or(model);
        let physics_at = Vec3::from(space::to_physics(spec.spawn.position));
        let dir = Vec3::from(space::to_physics(Vec3::new(spec.spawn.heading.cos(), spec.spawn.heading.sin(), 0.0)));
        let mut nav = RoadNav::new(NavKind::Direction, LaneType::Racing, SegmentFilter::default());
        // The half width sets the corridor inset the seat keeps the car's lateral position within.
        nav.half_width = model.physics.spec.dimension.x;
        if !nav.seat_in_valid_lane(&self.network, &self.index, physics_at, dir) {
            log::warn!("race: no road at the grid slot of racer {}", spec.id);
            return false;
        }
        nav.enable_trail(&self.network);
        // Action planning uses the native estimate; a physical launch trial includes delays absent from that curve.
        let own = measured::ai_performance_of_spec(&model.physics.spec, model.physics.tire_integration);
        let nos = &model.physics.spec.nos;
        let own_nitrous = blackbox_driver::NitrousHardware { capacity: nos.nos_capacity, boost: nos.torque_boost };
        let nitrous = blackbox_driver::NitrousLimits::matched(own_nitrous, &[spec.player_nitrous], spec.bias[2], false);
        log::info!(
            "race: racer {} nitrous own {:.2} s x{:.2}, player {:.2} s x{:.2}: usable {:.3} boost {:.3} bottle {:.2}",
            spec.id,
            own_nitrous.capacity,
            own_nitrous.boost,
            spec.player_nitrous.capacity,
            spec.player_nitrous.boost,
            nitrous.usable,
            nitrous.boost,
            nitrous.bottle_time
        );
        let mut state = RacerState::new(spec.id, own, spec.ai, spec.player, spec.bias, spec.base_skill, spec.speed)
            .with_nitrous(nitrous);
        state.held = spec.held;
        let start = Start { stagger: spec.id as u32 % 8, speed: spec.speed, cruise: Cruise::default(), patrol: false };
        let ground = WorldGround { collision, surfaces };
        let Some(mut car) = AiCar::place(model, Role::Racer(Box::new(state)), nav, spec.spawn, start, &ground) else {
            return false;
        };
        if let Some((name, _)) = super::super::racer_appearance::variant(&spec.model) {
            car.name = name.to_ascii_uppercase();
        }
        log::info!(
            "race: racer {} drives {} from ({:.0}, {:.0})",
            spec.id,
            car.name,
            spec.spawn.position.x,
            spec.spawn.position.y
        );
        self.admit(car);
        if let (Some(automatic), Some(car)) = (spec.person, self.cars.last_mut()) {
            car.seat_person(automatic);
        }
        true
    }

    /// The pedals a person holds in the racer `id` this frame. `false` when no person drives it.
    pub fn set_racer_pedals(&mut self, id: usize, pedals: crate::scenes::world::drive::DriveInput) -> bool {
        self.cars.iter_mut().find(|car| car.racer_id() == Some(id)).is_some_and(|car| car.set_pedals(pedals))
    }

    /// The racer's car as a camera follows it: place (render space), heading (radians from +X) and speed (m/s), blended
    /// `alpha` of the way between its last two physics steps.
    pub fn racer_followed(&self, id: usize, alpha: f32) -> Option<crate::viewer::camera::Followed> {
        let car = self.cars.iter().find(|car| car.racer_id() == Some(id))?;
        let pose = car.pose(alpha);
        let nose = pose.rotation * Vec3::X;
        Some(crate::viewer::camera::Followed {
            position: pose.position,
            heading: nose.y.atan2(nose.x),
            speed: car.speed(),
        })
    }

    /// The HUD state of the racer `id`'s car (split screen's second player).
    pub fn racer_hud(&self, id: usize) -> Option<crate::hud::HudState> {
        self.cars.iter().find(|car| car.racer_id() == Some(id)).map(AiCar::hud_state)
    }

    /// Physical and emulated racers provide their current body for the gate overlap test.
    pub fn race_bodies(&self) -> impl Iterator<Item = (usize, &blackbox_vehicle::rigid_body::RigidBody, f32)> + '_ {
        self.cars.iter().filter_map(|car| car.racer_id().map(|id| (id, car.race_body(), car.race_speed())))
    }

    /// The racers: index, place in physics space and speed.
    pub fn racers(&self) -> impl Iterator<Item = (usize, Vec3, f32)> + '_ {
        self.cars.iter().filter_map(|car| car.racer_id().map(|id| (id, car.race_position(), car.race_speed())))
    }

    /// What each racer's driver and car did in the last step: index and [`RaceDriving`].
    pub fn racers_driving(&self) -> impl Iterator<Item = (usize, RaceDriving)> + '_ {
        self.cars.iter().filter_map(|car| Some((car.racer_id()?, car.race_driving()?)))
    }

    /// The racer with this index.
    pub fn racer_mut(&mut self, id: usize) -> Option<&mut RacerState> {
        self.cars.iter_mut().filter_map(AiCar::racer_mut).find(|racer| racer.id == id)
    }

    /// Whether this rival currently moves by the off-world stand-in.
    pub fn racer_is_emulated(&self, id: usize) -> bool {
        self.cars.iter().find(|car| car.racer_id() == Some(id)).is_some_and(|car| !car.race_uses_physics())
    }

    /// Time covered by this rival's decision, only on ticks when it thinks.
    pub fn racer_decision_interval(&self, id: usize) -> Option<f32> {
        self.cars.iter().find(|car| car.racer_id() == Some(id))?.racer_decision_interval()
    }

    /// Takes the racer with this index out of the world (a racer that was knocked out).
    pub fn remove_racer(&mut self, id: usize) {
        self.cars.retain(|car| car.racer_id() != Some(id));
    }

    /// Releases every racer from the grid.
    pub fn release_racers(&mut self) {
        for racer in self.cars.iter_mut().filter_map(AiCar::racer_mut) {
            racer.held = false;
        }
    }

    /// Releases one rolling-start racer at its authored cutscene speed.
    pub(in crate::scenes::world) fn roll_racer_from_grid(&mut self, id: usize, speed: f32) {
        if let Some(car) = self.cars.iter_mut().find(|car| car.racer_id() == Some(id)) {
            car.roll_from_grid(speed);
        }
    }

    /// Which way the racer points on the minimap (render space).
    pub fn racer_heading(&self, id: usize) -> Option<[f32; 2]> {
        self.cars.iter().find(|car| car.racer_id() == Some(id)).map(AiCar::heading)
    }
}

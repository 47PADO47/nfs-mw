//! What a computer driver needs of the car: its controls set-up, a view of the state and gear changes.

use blackbox_vehicle::drivetrain::{GEAR_FIRST, GEAR_NEUTRAL, GEAR_REVERSE};
use blackbox_vehicle::steering::SteeringDevice;
use blackbox_vehicle::{ControlConfig, Ground};
use glam::{Mat3, Quat, Vec3};

use super::CarSim;
use crate::scenes::world::{road::Spawn, space};

#[cfg(test)]
#[path = "ai_acceleration_tests.rs"]
mod acceleration_tests;
#[cfg(test)]
#[path = "racer_launch_tests.rs"]
mod racer_launch_tests;

impl CarSim {
    /// Avoid projecting four patches on cars with no sliding tyres.
    pub(in crate::scenes::world) fn leaves_marks(&self) -> bool {
        (0..4).any(|wheel| self.vehicle.wheel(wheel).skid > 0.0)
    }

    /// Physical and smoothed revs must be compared with the same phase of the engine update.
    #[cfg(test)]
    pub(in crate::scenes::world) fn player_power_sample(&self) -> [f32; 4] {
        let power = self.vehicle.powertrain();
        [power.rpm_display(), power.throttle(), power.drive_torque(), self.vehicle.launch_strength()]
    }

    #[cfg(test)]
    pub(in crate::scenes::world) fn race_power_diagnostic(&self) -> String {
        let power = self.vehicle.powertrain();
        format!(
            "rpm={} gear={} throttle={} torque={} shifting={} slip={} nos={} {}",
            power.rpm(),
            power.gear(),
            power.throttle(),
            power.drive_torque(),
            power.shifting(),
            (0..4).map(|i| self.vehicle.wheel(i).slip).fold(0.0, f32::max),
            power.nos.boost,
            self.terrain_diagnostic()
        )
    }

    /// The engine's drive torque at the gearbox output this step, N m (for the race trace).
    pub(in crate::scenes::world) fn drive_torque(&self) -> f32 {
        self.vehicle.powertrain().drive_torque()
    }

    pub(in crate::scenes::world) fn set_race_catch_up(&mut self, cheat: f32, tire_steering_drag: Option<f32>) {
        let cheat = cheat.clamp(0.0, 0.5);
        self.vehicle.set_force_scales(blackbox_vehicle::vehicle::ForceScales {
            positive_drive_torque: 1.0 + 0.5 * cheat,
            nos_catch_up: cheat,
            drag: 1.0 - cheat,
            downforce: 1.0 + 0.5 * cheat,
            tire_steering_drag,
        });
    }

    /// Effective input after script, cinematic and arrest overrides; distinct from engine NOS engagement.
    pub fn nos_input(&self) -> bool {
        self.controls().nos
    }
    /// Current nitrous capability after tuning; tank level is separate telemetry.
    pub(in crate::scenes::world) fn nitrous_spec(&self) -> blackbox_vehicle::nos::NosSpec {
        let mut spec = self.vehicle.spec().nos;
        let tuning = self.vehicle.tunings.nos.clamp(-1.0, 1.0);
        spec.torque_boost *= 1.0 + 0.25 * tuning;
        spec.nos_capacity *= 1.0 - 0.25 * tuning;
        spec
    }
    /// Original destroyed-on-wheels sleep is independent of retirement brake controls.
    pub fn set_destroyed_non_player(&mut self, destroyed: bool) {
        let delay = (destroyed && !self.collision_role.player).then_some(2.0);
        self.vehicle.set_retirement_sleep_delay(delay);
        // The retiring driver's request and the destroyed chassis pedals are separate.
        self.vehicle.set_retirement_brakes(destroyed && !self.collision_role.player && self.collision_role.cop);
    }

    /// A parked car comes to rest as a wreck does, so that it does not creep down a slope, until something hits it.
    /// Its brake lamps are off once it stands.
    pub fn set_parked(&mut self, parked: bool) {
        const SETTLES: f32 = 0.5;
        if self.parked == parked {
            return;
        }
        self.parked = parked;
        self.vehicle.set_retirement_sleep_delay(parked.then_some(SETTLES));
    }

    pub fn finish_retirement_contacts(&mut self) {
        self.vehicle.finish_retirement_contacts();
    }

    /// Traffic starts supported by the road, including its bank and slope, with tangent velocity.
    /// Spec: `docs/specs/ai-traffic-spawning.md` section 12.
    pub fn place_traffic_moving(&mut self, ground: &dyn Ground, spawn: Spawn, speed: f32) -> bool {
        // A bike is driven by a person only: traffic and the police do not place one.
        if self.ride.is_some() {
            return false;
        }
        let [x, _, z] = space::to_physics(spawn.position);
        let top = spawn.position.z + 2.0;
        let Some(hit) = ground.hit(Vec3::new(x, top, z), Vec3::NEG_Y, 100.0) else { return false };
        let Some(up) = hit.normal.try_normalize() else { return false };
        if up.y <= f32::EPSILON || !hit.distance.is_finite() || !speed.is_finite() || !spawn.heading.is_finite() {
            return false;
        }
        let heading = Quat::from_rotation_y(-spawn.heading) * Vec3::Z;
        let forward = Vec3::new(heading.x, -(up.x * heading.x + up.z * heading.z) / up.y, heading.z).normalize();
        let right = up.cross(forward).normalize();
        let orientation = Quat::from_mat3(&Mat3::from_cols(right, up, forward));
        let position = Vec3::new(x, top - hit.distance + self.ride_lift() / up.y, z);
        if !position.is_finite() || !orientation.is_finite() {
            return false;
        }
        self.spin = [0.0; 4];
        self.drawn_steer = [0.0; 2];
        self.brake_lamp_age = 0.0;
        match speed > 0.0 {
            true => self.vehicle.place_moving(position, orientation, speed),
            false => self.vehicle.place(position, orientation),
        }
        self.previous_contact_pose = (self.vehicle.position(), self.vehicle.body().orientation);
        true
    }

    /// Re-seats a standing car on the ground under its four wheel contacts, as a car reset does (roadblock cars, spec
    /// `ai-pursuit-roadblocks.md` section 2.5): the contacts lie on the axles half a track either side; the pitch comes
    /// from the axles' midpoints, the roll from the sides' midpoints, the height from their centroid plus the ride lift.
    /// The fit is the rewrite's. False, leaving the car as it was, when a contact finds no ground.
    pub fn seat_on_wheels(&mut self, ground: &dyn Ground) -> bool {
        let position = self.vehicle.position();
        let rotation = self.vehicle.rotation();
        let forward = rotation.z_axis.with_y(0.0).normalize_or_zero();
        let right = Vec3::Y.cross(forward).normalize_or_zero();
        let chassis = &self.vehicle.spec().chassis;
        let axles = [chassis.front_axle, chassis.front_axle - chassis.wheel_base];
        let half_track = chassis.track_width.map(|w| w * 0.5);
        let lift = self.ride_lift();
        let contact = |axle: usize, side: f32| {
            let at = position + forward * axles[axle] + right * (side * half_track[axle]);
            let top = Vec3::new(at.x, position.y + 2.0, at.z);
            ground.hit(top, Vec3::NEG_Y, lift + 6.0).map(|hit| top - Vec3::Y * hit.distance)
        };
        let (Some(fl), Some(fr), Some(rl), Some(rr)) =
            (contact(0, -1.0), contact(0, 1.0), contact(1, -1.0), contact(1, 1.0))
        else {
            return false;
        };
        let (Some(along), Some(across)) =
            (((fl + fr) - (rl + rr)).try_normalize(), ((fr + rr) - (fl + rl)).try_normalize())
        else {
            return false;
        };
        let Some(up) = along.cross(across).try_normalize().filter(|up| up.y > 0.1) else { return false };
        let right = up.cross(along).normalize();
        let forward = right.cross(up);
        let middle = (axles[0] + axles[1]) * 0.5;
        let centroid = (fl + fr + rl + rr) * 0.25;
        let seated = centroid - forward * middle + up * lift;
        let orientation = Quat::from_mat3(&Mat3::from_cols(right, up, forward));
        if !seated.is_finite() || !orientation.is_finite() {
            return false;
        }
        self.vehicle.place(seated, orientation);
        self.previous_contact_pose = (self.vehicle.position(), self.vehicle.body().orientation);
        true
    }

    /// How far above the road the body's centre stands at rest: the body's half height and the higher axle's ride.
    pub fn ride_lift(&self) -> f32 {
        let spec = self.vehicle.spec();
        let ride = |axle| spec.chassis.axle(axle, self.vehicle.tunings.ride_height).ride;
        spec.dimension.y + ride(0).max(ride(1))
    }

    /// Model-origin clearance above the lowest frozen tyre contact, for an animated car on level ground.
    pub fn nis_ground_lift(&self) -> f32 {
        let origin = self.model_origin();
        let inverse = self.vehicle.rotation().transpose();
        (0..4).map(|wheel| -(inverse * (self.wheel_state(wheel).position - origin)).y).fold(f32::NEG_INFINITY, f32::max)
    }

    /// Wheelbase, track width and driven wheels in model order, for authored NIS body motion and burnout.
    pub fn nis_geometry(&self) -> (f32, f32, [bool; 4]) {
        let spec = self.vehicle.spec();
        let split = spec.transmission.torque_split;
        (spec.chassis.wheel_base, spec.chassis.track_width[0], [split != 0.0, split != 0.0, split != 1.0, split != 1.0])
    }

    /// The body box around the drawn model, in physics axes.
    pub fn box_bounds(&self) -> nfsmw_data::car::physics::CarBounds {
        nfsmw_data::car::physics::CarBounds { half_dimensions: self.vehicle.spec().dimension, pivot: self.pivot }
    }

    /// Tread bottoms relative to the drawn model origin, at zero suspension travel.
    /// A body with baked wheels uses its installed chassis footprint.
    pub fn scene_treads(&self, pose: super::CarPose) -> ([Vec3; 4], bool) {
        if let Some(tires) = self.visual_tires {
            return (
                std::array::from_fn(|i| tires[i].point(nfsmw_data::car::WheelPose { travel: 0.0, ..pose.wheels[i] })),
                true,
            );
        }
        let spec = self.vehicle.spec();
        let geometry = blackbox_vehicle::suspension::Geometry::new(&spec.chassis, &spec.tires, spec.dimension.y);
        let points = super::PHYSICS_WHEEL.map(|i| {
            let arm = geometry.arms[i];
            space::to_render((Vec3::new(arm.x, -self.ride_lift(), arm.z) + self.pivot).to_array())
        });
        (points, false)
    }

    /// Puts the car's body over the road point `road` (physics space), its nose along `forward` (which may climb or
    /// fall) and level across, rolling at `speed`, with no ground under it: the stand-in of a car off the loaded world
    /// (`ai/car/stand_in.rs`). The next step does not sweep from where the car was.
    pub fn place_kinematic(&mut self, road: Vec3, forward: Vec3, speed: f32) {
        // A bike is driven by a person only; a computer-driven car is never one.
        if self.ride.is_some() {
            return;
        }
        let Some(forward) = forward.try_normalize() else { return };
        let Some(right) = Vec3::Y.cross(forward).try_normalize() else { return };
        let up = forward.cross(right);
        let orientation = Quat::from_mat3(&Mat3::from_cols(right, up, forward));
        let position = road + Vec3::Y * self.ride_lift();
        if !position.is_finite() || !orientation.is_finite() || !speed.is_finite() {
            return;
        }
        self.vehicle.place_moving(position, orientation, speed.max(0.0));
        self.previous_contact_pose = (self.vehicle.position(), self.vehicle.body().orientation);
    }

    /// Makes the car take its controls from an AI: no dead zone, no automatic reverse or idle braking,
    /// the full steering angle for the input, and the gearbox shifts by itself.
    pub fn configure_ai(&mut self) {
        self.collision_role.player = false;
        self.vehicle.set_simple_chassis(Some(nfsmw_data::car::physics::simple_chassis_config()));
        self.vehicle.config = ControlConfig {
            dead_zone: 0.0,
            auto_reverse: false,
            auto_brake: false,
            automatic: true,
            steering_device: SteeringDevice::Ai,
            manual_clutch: false,
            h_shifter: false,
        };
    }

    /// A police car: the AI controls on the simple chassis with its own tires, as the original gives every police car
    /// (`docs/specs/cop-simple-chassis.md`).
    pub fn configure_police(&mut self) {
        self.configure_ai();
        self.vehicle.set_simple_tires(true);
    }

    /// A race opponent: the AI controls on the simple suspension with its own tires, which the original's behaviour
    /// selector gives racers whatever their `pvehicle` names (`docs/specs/race-play-path-parity.md`, pace evidence;
    /// the tire in `docs/specs/cop-simple-chassis.md`).
    pub fn configure_racer(&mut self) {
        self.configure_ai();
        self.vehicle.set_simple_tires(true);
    }

    /// Makes the car take its controls from a person on a computer-driven body (split screen): the player's own control
    /// set-up (dead zone, automatic reverse, idle braking, the pad's steering response) and chassis, so the car drives as the
    /// player's does. `automatic` is the person's gearbox.
    pub fn configure_human(&mut self, automatic: bool) {
        self.collision_role.player = false;
        self.vehicle.set_simple_chassis(None);
        self.vehicle.set_simple_tires(false);
        self.vehicle.config = ControlConfig { automatic, ..ControlConfig::default() };
    }

    /// Ordinary traffic selects its own suspension, independently of police and racer controls.
    pub fn configure_traffic(&mut self) {
        self.configure_ai();
        let config = nfsmw_data::car::physics::traffic_chassis_config(self.vehicle.spec());
        self.vehicle.set_rolling_chassis(Some(config));
    }

    /// What an AI driver needs to know of the car.
    pub fn driver_view(&self) -> blackbox_driver::VehicleView {
        let v = &self.vehicle;
        let velocity = v.linear_velocity();
        blackbox_driver::VehicleView {
            position: v.position(),
            forward: v.rotation().z_axis,
            forward_speed: v.forward_speed(),
            planar_speed: Vec3::new(velocity.x, 0.0, velocity.z).length(),
            speed: velocity.length(),
            gear_is_reverse: v.gear() == GEAR_REVERSE,
            max_steer: v.maximum_steering_degrees().to_radians(),
            in_shock: false,
            staging: false,
        }
    }

    /// Terrain-cache supporting normal, in physics space; upright fallback without a cached face.
    pub fn ground_normal(&self) -> Vec3 {
        self.vehicle.ground_reference.map_or(Vec3::Y, |ground| ground.normal)
    }

    /// The body's velocity in physics space.
    pub fn velocity(&self) -> Vec3 {
        self.vehicle.linear_velocity()
    }

    pub fn shift_reverse(&mut self) {
        self.vehicle.shift_to(GEAR_REVERSE);
    }

    pub fn shift_first(&mut self) {
        self.vehicle.shift_to(GEAR_FIRST);
    }

    pub fn shift_neutral(&mut self) {
        self.vehicle.shift_to(GEAR_NEUTRAL);
    }
}

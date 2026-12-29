//! Temporary AI ownership of the player's car during a pursuit breaker's cut: the AI's input mapping and the simple
//! chassis, as the original's `EEnableAIPhysics` gives it (the suspension behaviour `SuspensionSimple`,
//! `docs/specs/pursuit-breaker-moment.md` section 5). The player's own controls and chassis come back afterwards; the
//! collision role and the physical body stay.

use blackbox_vehicle::ControlConfig;
use blackbox_vehicle::steering::SteeringDevice;
use blackbox_vehicle::vehicle::SimpleChassisConfig;

use super::{BodyGeometryFrame, Impact, PropWorld};

/// The player's own controls, chassis and tire choice, kept while the cut owns the car.
pub(super) type Saved = (ControlConfig, Option<SimpleChassisConfig>, bool);

impl super::CarSim {
    pub(in crate::scenes::world) fn scene_spec(&self) -> &blackbox_vehicle::VehicleSpec {
        self.vehicle.spec()
    }

    /// Temporary collision car for an actor borrowed from a race. Use its actual
    /// tuned chassis and model dimensions without moving or damaging the live car.
    pub(in crate::scenes::world) fn scene_copy(&self) -> Self {
        let physics = super::CarPhysics {
            spec: self.vehicle.spec().clone(),
            effect_source: self.effect_source,
            tire_integration: self.vehicle.tire_integration(),
            jump_config: self.vehicle.jump_config,
            bounds: nfsmw_data::car::physics::CarBounds {
                half_dimensions: self.vehicle.spec().dimension,
                pivot: self.pivot,
            },
            walls: self.walls,
            geometry: self.geometry.clone(),
            reactions: self.reactions.clone(),
            events: None,
            bike: None,
        };
        let mut sim = Self::new(physics, self.rest_height);
        sim.vehicle.config = self.vehicle.config;
        sim.vehicle.config.auto_reverse = false;
        sim.vehicle.tunings = self.vehicle.tunings;
        sim.vehicle.set_simple_chassis(self.vehicle.simple_chassis());
        sim.vehicle.set_simple_tires(self.vehicle.simple_tires());
        sim.collision_role = self.collision_role;
        sim.collision_racer = self.collision_racer;
        sim
    }

    pub(in crate::scenes::world) fn prepare_scene_wheels(
        &mut self,
        dt: f32,
        ground: &dyn blackbox_vehicle::ground::Ground,
    ) {
        self.vehicle.prepare_scene_wheels(dt, ground);
    }

    /// Place a scene-owned car from its animated model origin and carry the channel's velocity into physics.
    pub(in crate::scenes::world) fn place_scene_body(
        &mut self,
        origin: glam::Vec3,
        orientation: glam::Quat,
        velocity: glam::Vec3,
    ) {
        let position = origin + orientation * self.pivot;
        self.vehicle.place_moving(position, orientation, velocity.dot(orientation * glam::Vec3::Z));
        self.vehicle.body_mut().linear_velocity = velocity;
        self.previous_contact_pose = (position, orientation);
    }

    /// The street furniture a car on its clip drives into, after [`Self::place_scene_body`]: a post or a mailbox flies off
    /// with the car's speed. The car itself keeps to its clip: the next step places it again.
    pub(in crate::scenes::world) fn strike_scene_props(&mut self, props: &mut PropWorld) {
        let geometry = self.geometry.clone();
        let previous = self.previous_contact_pose;
        let frame = geometry.as_ref().map(|g| BodyGeometryFrame { geometry: &g.body, previous });
        let mut impact = Impact::default();
        let player = self.collision_role.player;
        props.collide_vehicle_admitted(
            &mut self.vehicle,
            frame.map(|frame| crate::scenes::world::props::VehicleSweep { frame, travel: glam::Vec3::ZERO }),
            &mut impact,
            self.sound_identity,
            player,
            || true,
        );
        self.queue_body_effects(&impact);
    }

    pub fn cinematic_control(&mut self, active: bool) {
        if active {
            if self.cinematic_controls.is_none() {
                let chassis = (self.vehicle.config, self.vehicle.simple_chassis(), self.vehicle.simple_tires());
                self.cinematic_controls = Some(chassis);
            }
            self.vehicle.config = ControlConfig {
                dead_zone: 0.0,
                auto_reverse: false,
                auto_brake: false,
                automatic: true,
                steering_device: SteeringDevice::Ai,
                manual_clutch: false,
                h_shifter: false,
            };
            self.vehicle.set_simple_chassis(Some(nfsmw_data::car::physics::simple_chassis_config()));
            self.vehicle.set_simple_tires(true);
            return;
        }
        if let Some((config, chassis, tires)) = self.cinematic_controls.take() {
            self.vehicle.config = config;
            self.vehicle.set_simple_chassis(chassis);
            self.vehicle.set_simple_tires(tires);
        }
    }
}

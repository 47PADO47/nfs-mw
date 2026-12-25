//! Putting the car on the road: respawn requests, placing it, swapping the model.

use blackbox_collision::CollisionWorld;
use nfsmw_data::car::physics::{CarPhysics, SurfaceTable};

use super::ground::WorldGround;
use super::road::Spawn;
use super::sim::CarSim;
use super::{CarRig, Drive, SpawnRequest, reset_trail};
use crate::scenes::world::vehicle_effects::VehicleEffects;

mod strict;
#[cfg(test)]
mod tests;

pub use strict::Strict;

impl Drive {
    /// Ask for the car to be put on the road nearest `near`, keeping `heading` if given.
    pub fn respawn_near(&mut self, near: [f32; 2], heading: Option<f32>) {
        self.reset.pending = None;
        self.tail_trails.clear();
        self.effects.disconnect();
        self.vehicle_effects.clear();
        self.request = Some(SpawnRequest { near, heading, exact: None, strict: false });
    }

    /// A garage exit uses its authored marker, waiting for the ground instead of moving to a different road.
    pub fn respawn_at(&mut self, spawn: Spawn) {
        self.respawn_near([spawn.position.x, spawn.position.y], Some(spawn.heading));
        if let Some(request) = &mut self.request {
            request.exact = Some(spawn);
            request.strict = true;
        }
    }

    /// The last place the car was on a road.
    pub fn last_good(&self) -> Option<Spawn> {
        self.last_good
    }

    /// Put the car back where it last stood on a road, if it ever did.
    pub fn restore_last_good(&mut self) -> bool {
        let Some(good) = self.last_good else { return false };
        self.reset.pending = None;
        self.tail_trails.clear();
        self.effects.disconnect();
        self.vehicle_effects.clear();
        self.request = Some(SpawnRequest {
            near: [good.position.x, good.position.y],
            heading: None,
            exact: Some(good),
            strict: false,
        });
        true
    }

    /// A reset: the car goes back to the oldest place of its trail (`reset_trail.rs`), on the road there when one is close.
    /// False, with nothing asked, when the trail is empty.
    pub fn request_reset(&mut self) -> bool {
        let Some(crumb) = self.reset.trail.oldest() else { return false };
        self.reset_to(crumb);
        true
    }

    /// The car goes back to `crumb`, on the road there when one is close.
    pub(super) fn reset_to(&mut self, crumb: reset_trail::Crumb) {
        self.tail_trails.clear();
        self.effects.disconnect();
        self.vehicle_effects.clear();
        let near = [crumb.position.x, crumb.position.y];
        self.request = Some(SpawnRequest { near, heading: Some(crumb.heading), exact: None, strict: false });
        self.reset.pending = Some(crumb);
    }

    /// The place the reset being served goes back to, `None` for any other placement.
    pub fn pending_reset(&self) -> Option<reset_trail::Crumb> {
        self.reset.pending
    }

    /// Give up waiting for a road (none was found).
    pub fn cancel_request(&mut self) {
        self.request = None;
        self.reset.pending = None;
    }

    /// Put the car on `spawn`, standing still. False when `ground` has no road there.
    pub fn spawn(&mut self, spawn: Spawn, collision: &CollisionWorld, surfaces: &SurfaceTable) -> bool {
        let ground = WorldGround { collision, surfaces };
        let request = self.request.take();
        let spawn = match request {
            // Keep facing the way the car did: the road runs both ways.
            Some(SpawnRequest { heading: Some(h), exact: None, .. }) if (spawn.heading - h).cos() < 0.0 => {
                Spawn { heading: spawn.heading + std::f32::consts::PI, ..spawn }
            }
            _ => spawn,
        };
        let rest = self.rig.rest_heights();
        let sim = self.sim.get_or_insert_with(|| CarSim::new(self.physics.clone(), rest));
        sim.set_tunings(self.tunings);
        sim.set_visual_tires(self.rig.visual_tires());
        sim.set_wheel_visuals(self.rig.wheel_visuals());
        for (zone, severity, glazed) in self.queued_hits.drain(..) {
            sim.inflict(zone, severity, glazed);
        }
        let strict = request.filter(|r| r.strict);
        if !sim.place_moving(&ground, spawn, self.pending_speed) {
            // An exact placement (a race start) keeps its request and its speed: it waits for its ground.
            self.request = strict;
            if strict.is_none() {
                self.pending_speed = 0.0;
            }
            return false;
        }
        sim.configure_player_launch(self.launch_cancel_on_shift);
        sim.set_race_staging(self.gridded);
        self.pending_speed = 0.0;
        self.strict_since = None;
        // Only a reset starts the 2 s grace; any other placement (a jump, a race start) ends one that runs, and every
        // placement starts the trail again: a reset's trail holds the place it went to.
        sim.end_reset_collision_grace();
        self.reset.flip.clear();
        self.under_map = Default::default();
        match self.reset.pending.take() {
            Some(_) => {
                sim.begin_reset_collision_grace();
                self.reset.trail.reset_to(reset_trail::Crumb { position: spawn.position, heading: spawn.heading });
            }
            None => self.reset.trail = Default::default(),
        }
        self.effects.disconnect();
        let pose = sim.pose();
        self.tail_trails.clear();
        self.vehicle_effects.clear();
        (self.previous, self.current) = (pose, pose);
        self.telemetry = sim.telemetry();
        self.gauges.snap(sim.gauge_sample());
        self.clear_visual_rpm();
        self.alpha = 0.0;
        self.chase.snap();
        self.cut_rider_cam();
        // Placement can complete with the garage open, before any driving ticks.
        self.follow(collision, (0.0, 0.0), 0.0);
        self.cut.arm();
        self.steps = 0;
        self.fall.reset();
        self.left_road = Default::default();
        self.road_check_elapsed = 0.0;
        self.last_good = Some(spawn);
        true
    }

    /// Swap the car model; the car is put back on the road where it stands.
    pub fn set_car(
        &mut self,
        renderer: &mut dyn blackbox_gfx::RenderBackend,
        name: String,
        rig: CarRig,
        physics: CarPhysics,
        visuals: nfsmw_data::vehicle_effects::VisualEffectsData,
    ) {
        std::mem::replace(&mut self.rig, rig).release(renderer);
        self.tail_trails.clear();
        self.vehicle_effects = VehicleEffects::new(visuals);
        self.physics = physics;
        self.grid_motion = None;
        self.performance = Default::default();
        self.tuning = Default::default();
        self.tunings = Default::default();
        self.flames.set_performance(self.performance);
        self.flames.unload();
        self.effects.clear();
        self.car_name = name;
        self.sound_car = None;
        if self.sim.take().is_some() {
            let at = self.current.position;
            self.request =
                Some(SpawnRequest { near: [at.x, at.y], heading: Some(self.heading()), exact: None, strict: false });
        }
    }

    /// Whether the camera jumped since the last call (the car was placed on the road).
    pub fn take_camera_cut(&mut self) -> bool {
        self.cut.take()
    }
}

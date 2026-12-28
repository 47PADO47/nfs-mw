//! The sound side of a computer-driven car: the cooldown that keeps a traffic car's horn and near-miss sounds from
//! repeating, and what the traffic or race-opponent sound producers read of it.

use super::AiCar;

impl AiCar {
    /// Whether the car may play a sound now (its cooldown has run out).
    pub fn ready(&self) -> bool {
        self.quiet <= 0.0
    }

    /// Starts the cooldown after the car played a sound of `cooldown` seconds.
    pub fn sounded(&mut self, cooldown: f32) {
        self.quiet = cooldown;
    }

    /// Counts the cooldown down by one physics step.
    pub fn tick_quiet(&mut self) {
        self.quiet = (self.quiet - self.step_delta).max(0.0);
    }
}

impl AiCar {
    pub fn audio_emitter(&self) -> crate::audio::traffic::TrafficEmitter {
        use crate::scenes::world::space;
        let body = self.sim.body();
        crate::audio::traffic::TrafficEmitter {
            id: self.render_id,
            body: self.sim.sound_identity(),
            profile: self.audio_profile,
            position: space::to_render(body.position.to_array()),
            forward: space::to_render((body.orientation * glam::Vec3::Z).to_array()),
            velocity: space::to_render(body.linear_velocity.to_array()),
        }
    }
}

impl AiCar {
    pub(in crate::scenes::world::ai) fn scene_engine(
        &mut self,
        velocity: glam::Vec3,
        nitrous: bool,
        curve: Option<nfsmw_data::sound::NisRev>,
        neutral: Option<(f32, f32)>,
    ) {
        self.nis_look.velocity = velocity;
        self.nis_look.nitrous = nitrous;
        self.nis_look.rev = curve
            .map(|point| {
                let t = self.sim.telemetry();
                let rpm = crate::scenes::world::drive::sound::physics_rpm_fraction(point.rpm, t.idle, t.red_line);
                (rpm, (point.torque / 100.0).clamp(0.0, 1.0))
            })
            .or(neutral);
    }

    pub(in crate::scenes::world::ai) fn scene_flames(&self) -> Option<(glam::Vec3, bool)> {
        self.nis_pose.map(|pose| (pose.position, self.nis_look.nitrous))
    }

    /// What a race opponent's engine voice reads of it; `None` for any other car (`authored-traffic-audio.md`
    /// "Actor roles").
    pub fn racer_emitter(&self) -> Option<crate::audio::traffic::RacerEmitter> {
        use crate::scenes::world::space;
        if !self.is_racer() {
            return None;
        }
        let body = self.sim.body();
        let t = self.sim.telemetry();
        let car = self.name.split(':').next().unwrap_or(&self.name).to_ascii_lowercase();
        let mut emitter = crate::audio::traffic::RacerEmitter {
            id: self.render_id,
            body: self.sim.sound_identity(),
            car,
            position: space::to_render(body.position.to_array()),
            forward: space::to_render((body.orientation * glam::Vec3::Z).to_array()),
            velocity: space::to_render(body.linear_velocity.to_array()),
            rpm_pct: crate::scenes::world::drive::sound::physics_rpm_fraction(t.rpm, t.idle, t.red_line),
            throttle: self.controls.gas.clamp(0.0, 1.0),
            wheels_on_ground: u8::try_from(t.wheels_on_ground.min(4)).unwrap_or(4),
        };
        if let Some(pose) = self.nis_pose {
            emitter.position = pose.position;
            emitter.forward = pose.rotation * glam::Vec3::X;
            emitter.velocity = self.nis_look.velocity;
            if let Some((rpm, throttle)) = self.nis_look.rev {
                emitter.rpm_pct = rpm;
                emitter.throttle = throttle;
            }
        }
        Some(emitter)
    }
}

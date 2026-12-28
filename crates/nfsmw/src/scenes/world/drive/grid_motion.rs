//! Race engine roll is local to the body and lamps. See player-countdown-drivetrain.md.
use blackbox_attrib::Database;
use blackbox_vehicle::VehicleSpec;
use glam::Quat;

use super::Drive;

#[derive(Default)]
pub(super) struct GridMotion {
    response: f32,
    limit: f32,
    rate: f32,
    frequency: f32,
    minimum: f32,
    amplitude: f32,
    power: [f32; 2],
    clock: f32,
    last_power: f32,
    kick: f32,
    previous: f32,
    angle: f32,
}

impl GridMotion {
    fn read(db: &Database, name: &str, spec: &VehicleSpec) -> Option<Self> {
        let name = nfsmw_data::car::mods::handling_record(name);
        let row = db.collection("ecar", &name.to_ascii_lowercase())?;
        let get = |key| row.get_f32(key).filter(|v| v.is_finite() && *v >= 0.0);
        Some(Self {
            response: get("EngineRev")?,
            limit: get("EngineRevAngle")?,
            rate: get("EngineRevSpeed")?,
            frequency: get("EngineVibrationFreq")?,
            minimum: get("EngineVibrationMin")?,
            amplitude: get("EngineVibrationMax")?,
            power: power_range(spec)?,
            ..Self::default()
        })
    }

    pub(super) fn step(&mut self, spec: &VehicleSpec, [rpm, throttle, boost]: [f32; 3], dt: f32) {
        let engine = &spec.engine;
        let output = engine.horse_power(engine.torque_nm(rpm) * (1.0 + boost), throttle, rpm);
        let power = ((output - self.power[0]) / (self.power[1] - self.power[0])).clamp(0.0, 1.0);
        let speed = ((rpm - engine.idle) / (engine.max_rpm - engine.idle)).clamp(0.0, 1.0);
        self.advance(power, speed, dt);
    }

    fn advance(&mut self, power: f32, speed: f32, dt: f32) {
        if dt <= 0.0 || !dt.is_finite() || !power.is_finite() || !speed.is_finite() {
            return;
        }
        let mut change = power - self.last_power;
        if change.abs() < 0.005 {
            change = 0.0;
        }
        self.last_power += change;
        let maximum = self.limit * speed * power;
        let target = maximum * (change / dt * self.response / 0.2).clamp(0.0, 1.0);
        let travel = self.rate * dt;
        self.kick = (self.kick + (target - self.kick).clamp(-travel, travel)).clamp(0.0, maximum);
        self.clock = (self.clock + dt) % 10.0;
        let phase = self.clock * self.frequency * std::f32::consts::TAU;
        self.previous = self.angle;
        self.angle = self.kick + (self.minimum + self.amplitude * speed) * speed * phase.sin();
    }
}

/// Horsepower is proportional to torque times rpm on both ends of the interval.
fn power_range(spec: &VehicleSpec) -> Option<[f32; 2]> {
    let e = &spec.engine;
    if e.torque.len() < 2 || e.max_rpm <= e.idle {
        return None;
    }
    let low = e.horse_power(e.torque_nm(e.idle), 1.0, e.idle);
    let step = (e.max_rpm - e.idle) / (e.torque.len() - 1) as f32;
    let mut high = low;
    for (i, &torque) in e.torque.iter().enumerate() {
        let rpm = e.idle + step * i as f32;
        let boost = spec.induction.full_boost(rpm, e.idle, e.red_line);
        high = high.max(torque * (1.0 + boost) * rpm / 5252.0);
    }
    (high.is_finite() && high > low).then_some([low, high])
}

impl Drive {
    pub(in crate::scenes::world) fn stage_race(&mut self, held: bool, db: &Database) {
        self.hold_on_grid(held);
        self.grid_motion = None;
        if held && self.physics.bike.is_none() {
            let name = self.rig.model().car_type.as_deref().unwrap_or(&self.car_name);
            self.grid_motion = GridMotion::read(db, name, &self.physics.spec);
        }
    }

    pub(in crate::scenes::world) fn body_tilt(&self) -> Quat {
        if self.nis_pose.is_some() {
            return self.nis_body_tilt;
        }
        let Some(motion) = &self.grid_motion else { return Quat::IDENTITY };
        let angle = motion.previous + (motion.angle - motion.previous) * self.alpha.clamp(0.0, 1.0);
        Quat::from_rotation_x(angle.to_radians())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_rising_load_kicks_and_idle_is_still() {
        let mut m = GridMotion { response: 1.0, rate: 6.0, limit: 3.0, ..Default::default() };
        for _ in 0..10 {
            m.advance(0.0, 0.0, 1.0 / 60.0);
        }
        assert_eq!(m.angle, 0.0);
        m.advance(0.7, 0.8, 1.0 / 60.0);
        assert!((m.angle - 0.1).abs() < 1e-5);
        m.advance(0.703, 0.8, 1.0 / 60.0);
        assert_eq!(m.angle, 0.0);
        m.advance(0.9, 0.9, 1.0 / 60.0);
        m.advance(0.0, 0.5, 1.0 / 144.0);
        assert_eq!(m.angle, 0.0);
    }

    #[test]
    fn vibration_follows_the_clock_and_engine_speed() {
        for hz in [60, 120, 144] {
            let mut m = GridMotion { frequency: 10.0, minimum: 0.1, amplitude: 0.2, ..Default::default() };
            for i in 1..=hz {
                m.advance(0.0, 0.5, 1.0 / hz as f32);
                let expected = 0.1 * (std::f32::consts::TAU * 10.0 * i as f32 / hz as f32).sin();
                assert!((m.angle - expected).abs() < 0.0001);
            }
        }
        assert!(power_range(&VehicleSpec::example()).is_some());
    }
}

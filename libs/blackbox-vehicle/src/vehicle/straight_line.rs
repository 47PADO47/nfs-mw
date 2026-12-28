//! Optional chassis rules for a straight-line event; `docs/specs/drag-chassis.md`.

use super::Vehicle;
use crate::tires::StepScales;

/// Fixed scales that replace the speed curves and slide assists. The caller supplies all game-specific values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StraightLineConfig {
    /// Lateral force scale at every speed.
    pub lateral_grip: f32,
    /// Friction limit scale at every speed, outside reverse gear.
    pub traction: f32,
    /// The smallest downforce scale.
    pub min_downforce: f32,
    /// The rear stability gain at every speed.
    pub yaw_assist: f32,
    /// Extra scale of the tires' yaw torque on the full chassis.
    pub yaw_torque: f32,
}

impl StraightLineConfig {
    pub(super) fn scales(&self, scales: StepScales, reverse: bool) -> StepScales {
        let traction_scale = if reverse { scales.traction_scale } else { self.traction };
        StepScales { grip_scale: self.lateral_grip, traction_scale, ..scales }
    }
}

impl Vehicle {
    /// Selects the straight-line rules, which also disable the burnout and drift states.
    pub fn set_straight_line(&mut self, config: Option<StraightLineConfig>) {
        self.straight_line = config;
    }

    pub fn straight_line(&self) -> Option<StraightLineConfig> {
        self.straight_line
    }

    pub(super) fn downforce_scale(&self) -> f32 {
        let scale = self.force_scales.downforce;
        self.straight_line.map_or(scale, |config| scale.max(config.min_downforce))
    }

    /// The simple chassis keeps its ordinary yaw torque.
    pub(super) fn yaw_torque_scale(&self) -> f32 {
        let ordinary = self.spec.tires.yaw_speed;
        if self.simple_chassis.is_some() {
            return ordinary;
        }
        self.straight_line.map_or(ordinary, |config| ordinary * config.yaw_torque)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VehicleSpec;
    use glam::{Quat, Vec3};

    const CONFIG: StraightLineConfig =
        StraightLineConfig { lateral_grip: 3.0, traction: 1.1, min_downforce: 1.5, yaw_assist: 0.1, yaw_torque: 1.6 };

    #[test]
    fn fixed_scales_replace_the_speed_curves_except_reverse_traction() {
        for speed in [0.0, 15.0, 60.0] {
            let ordinary = StepScales::new(speed, false);
            let fixed = CONFIG.scales(ordinary, false);
            assert_eq!((fixed.grip_scale, fixed.traction_scale), (3.0, 1.1));
            assert_eq!(fixed.max_slip, ordinary.max_slip);
        }
        let reverse = CONFIG.scales(StepScales::new(3.0, true), true);
        assert_eq!((reverse.grip_scale, reverse.traction_scale), (3.0, 2.0));
    }

    #[test]
    fn downforce_keeps_a_larger_catch_up_scale() {
        let mut car = Vehicle::new(VehicleSpec::example());
        assert_eq!(car.downforce_scale(), 1.0);
        car.set_straight_line(Some(CONFIG));
        assert_eq!(car.downforce_scale(), 1.5);
        car.set_force_scales(super::super::ForceScales { downforce: 1.75, ..Default::default() });
        assert_eq!(car.downforce_scale(), 1.75);
    }

    #[test]
    fn yaw_torque_changes_only_on_the_full_chassis() {
        let mut car = Vehicle::new(VehicleSpec::example());
        let ordinary = car.yaw_torque_scale();
        car.set_straight_line(Some(CONFIG));
        assert_eq!(car.yaw_torque_scale(), ordinary * 1.6);
        car.set_simple_chassis(Some(super::super::SimpleChassisConfig {
            ride_extra: [0.0; 3],
            steering_range: [45.0, 45.0],
            landing_angular_retention: Vec3::ONE,
        }));
        assert_eq!(car.yaw_torque_scale(), ordinary);
    }

    #[test]
    fn a_sideways_slide_never_enters_the_drift_state() {
        let mut car = Vehicle::new(VehicleSpec::example());
        car.place_moving(Vec3::Y, Quat::IDENTITY, 40.0);
        car.body_slip = 0.5;
        car.controls.gas = 1.0;
        let mut straight = car.clone();
        straight.set_straight_line(Some(CONFIG));
        for _ in 0..30 {
            car.tune_tires(1.0 / 60.0, 40.0, Vec3::ZERO);
            straight.tune_tires(1.0 / 60.0, 40.0, Vec3::ZERO);
        }
        assert!(car.drift.value > 0.0);
        assert_eq!(straight.drift.value, 0.0);
    }
}

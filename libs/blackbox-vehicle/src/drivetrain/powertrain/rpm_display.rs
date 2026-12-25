//! The smoothed engine speed the gauges and the sound read.

use super::Powertrain;
use crate::drivetrain::spec::{GEAR_FIRST, GEAR_NEUTRAL};
use crate::math::rad_to_rpm;

impl Powertrain {
    pub(super) fn smooth_rpm(&mut self, dt: f32) {
        let inertia = self.engine.inertia(self.gear == GEAR_NEUTRAL);
        let open = self.clutch.state == crate::engine::ClutchState::Disengaged;
        let fast = ((self.shifting() || open) && self.gear > GEAR_FIRST) || self.gear == GEAR_NEUTRAL;
        let max_decel = -(if fast { 15.0 } else { 2.5 }) * 1000.0 / inertia;
        let new = rad_to_rpm(self.omega);
        let old = self.rpm_display;
        let mut n = new;
        if (new - old) / dt < max_decel {
            n = (old + max_decel * dt).max(new);
        }
        self.rpm_display = 0.55 * n + 0.45 * old;
    }
}

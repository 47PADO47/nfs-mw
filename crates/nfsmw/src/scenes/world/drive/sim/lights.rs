//! The vehicle FX task admits sustained NPC braking without changing physical controls.
use super::CarSim;

impl CarSim {
    pub(super) fn advance_lamps(&mut self, brake: f32, dt: f32) {
        if self.collision_role.player {
            return;
        }
        self.brake_lamp_age = match brake > 0.0 {
            true => self.brake_lamp_age + dt,
            false => 0.0,
        };
    }

    pub fn lamp_brake(&self) -> f32 {
        if self.parked && self.velocity().length() < 1.0 {
            return 0.0;
        }
        let on = match self.collision_role.player {
            true => self.controls().brake > 0.0,
            false => self.brake_lamp_age > 0.5,
        };
        f32::from(u8::from(on))
    }

    /// The steering, -1 to 1, positive to the right.
    pub fn steering_input(&self) -> f32 {
        self.controls().steering
    }

    /// How hard the throttle is pressed, 0 to 1.
    pub fn gas_pedal(&self) -> f32 {
        self.controls().gas
    }

    /// How hard the brake is pressed, 0 to 1.
    pub fn brake_pedal(&self) -> f32 {
        self.controls().brake
    }

    pub fn lamp_damage(&self) -> u32 {
        self.events.as_ref().map_or(0, |events| events.broken_lights())
    }
}

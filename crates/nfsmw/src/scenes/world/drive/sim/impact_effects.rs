use super::*;
use crate::scenes::world::impact_effects::{Contact, RawContact};
use blackbox_vehicle::WheelState;

/// The attribute class of the vehicle an effect contact names, hashed at compile time.
const PVEHICLE_CLASS: u32 = blackbox_attrib::vlt_hash("pvehicle");

/// Below this speed, metres a second, a wheel that turns backwards in a forward gear is turned by the brake that holds it.
const HELD_SPEED: f32 = 1.5;

/// Whether the brake of a standing car, not the engine or the road, turns a wheel. The brakes of a standing burnout can
/// throw the held wheels into a short backward spin, which must not smoke.
fn turned_by_the_brake(angular_velocity: f32, gear: i32, speed: f32) -> bool {
    gear >= 0 && speed < HELD_SPEED && angular_velocity < 0.0
}

impl CarSim {
    /// The state of wheel `index` as its effects show it.
    pub(super) fn smoking_wheel(&self, index: usize) -> WheelState {
        let mut wheel = self.wheel_state(index);
        let speed = self.effect_velocity().length();
        if turned_by_the_brake(wheel.simulated_angular_velocity, self.telemetry().gear, speed) {
            wheel.smoke = 0.0;
        }
        wheel
    }

    /// The box that keeps tyre smoke out of the car, at the pose it is drawn at.
    pub(in crate::scenes::world) fn smoke_body(
        &self,
        pose: &crate::scenes::world::drive::CarPose,
    ) -> Option<crate::scenes::world::effects::smoke_body::SmokeBody> {
        let half = self.vehicle.body().dimension();
        crate::scenes::world::effects::smoke_body::SmokeBody::new(pose, half, self.pivot)
    }

    pub(in crate::scenes::world) fn take_impact_effects(&mut self) -> Vec<Contact> {
        std::mem::take(&mut self.pending_effects)
    }
    /// As [`Self::take_impact_effects`], appended to `out`: the car keeps its queue's capacity for the next tick.
    pub(in crate::scenes::world) fn drain_impact_effects_into(&mut self, out: &mut Vec<Contact>) {
        out.append(&mut self.pending_effects);
    }
    pub(super) fn queue_effect(&mut self, raw: RawContact) {
        if self.effect_source == 0 || self.pending_effects.len() >= 4096 {
            return;
        }
        self.pending_effects.push(Contact {
            source: blackbox_attrib::RefSpec { class: PVEHICLE_CLASS, collection: self.effect_source },
            owner: self.effect_owner,
            lifetime: std::rc::Rc::downgrade(&self.effect_lifetime),
            raw,
        });
    }
    pub(super) fn queue_ground_effects(&mut self) {
        let body = self.vehicle.body();
        let rot = body.rotation();
        let bottom_point = body.position - rot.y_axis * body.dimension().y - rot.z_axis * body.dimension().z * 0.75;
        let contacts: Vec<_> = self
            .vehicle
            .body_contacts()
            .iter()
            .filter(|c| c.impulse_delta_v > 0.0)
            .map(|c| {
                let bottom = self.wheels_down() > 2 && rot.y_axis.dot(c.normal) > 0.2;
                let mut raw = RawContact::ground(c, body.linear_velocity);
                raw.point = if bottom { bottom_point } else { c.point };
                raw.bottom = bottom;
                raw
            })
            .collect();
        for raw in contacts {
            self.queue_effect(raw);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_wheel_the_brake_turns_on_a_standing_car_is_kept_from_smoking() {
        assert!(turned_by_the_brake(-9.9, 1, 0.18), "a held front wheel of a burnout in first gear");
        assert!(!turned_by_the_brake(75.0, 1, 0.18), "the driven wheel of that burnout");
        assert!(!turned_by_the_brake(-75.0, -1, 0.3), "a burnout in reverse");
        assert!(!turned_by_the_brake(-20.0, 1, 8.0), "a car that slides backwards");
    }
}

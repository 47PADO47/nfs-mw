//! World box triggers use the predicted vehicle volume. See `docs/specs/race-mode.md` section 3.
use blackbox_race::Gate;
use blackbox_vehicle::rigid_body::{Obb, RigidBody, box_contact};
use glam::{Mat3, Vec3};

pub(super) fn touches(gate: &Gate, body: &RigidBody, dt: f32) -> bool {
    let motion = body.linear_velocity * dt;
    let car = Obb { centre: body.position + motion, axes: body.rotation(), half: body.dimension() };
    overlap(gate, car, motion)
}

fn overlap(gate: &Gate, car: Obb, motion: Vec3) -> bool {
    let reach = car.half.length() + motion.length();
    if gate.local(car.centre).abs().cmpgt(gate.half + Vec3::splat(reach)).any() {
        return false;
    }
    let trigger = Obb {
        centre: gate.centre,
        axes: Mat3::from_cols(gate.side, gate.up, gate.forward),
        half: Vec3::new(gate.half.y, gate.half.z, gate.half.x),
    };
    box_contact(&car, &trigger, motion, Vec3::ZERO).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_car_can_clip_a_checkpoint_without_its_centre_entering_the_gate() {
        let gate = Gate::new(Vec3::ZERO, Vec3::Z, Vec3::Y, [2.0, 40.0, 10.0]);
        let car = |x| Obb { centre: Vec3::new(x, 0.0, 0.0), axes: Mat3::IDENTITY, half: Vec3::new(0.9, 0.7, 2.1) };
        let motion = Vec3::Z * 1.4;
        let edge = car(-20.5);
        assert!(!gate.touches(edge.centre - motion, edge.centre));
        assert!(overlap(&gate, edge, motion));
        assert!(!overlap(&gate, car(-21.0), motion));
        let sideways = Obb { axes: Mat3::from_rotation_y(std::f32::consts::FRAC_PI_2), ..car(-21.0) };
        assert!(overlap(&gate, sideways, motion));
        assert!(!overlap(&gate, Obb { centre: Vec3::Y * 6.0, ..edge }, motion));
    }
}

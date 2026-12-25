//! Ordered ground support of the body, used when suspension bottoms out or a car overturns.

use super::Vehicle;
use crate::ground::Ground;
use crate::rigid_body::BOX_CORNERS;
use glam::Vec3;

/// A body answers at most this many ground contacts in one step.
const MAX_CONTACTS: usize = 16;

impl Vehicle {
    pub(super) fn collide_body_with_ground(&mut self, ground: &dyn Ground, dt: f32) -> usize {
        let (position, rotation) = (self.body.position, self.body.rotation());
        let contact = |point: &Vec3| self.body.ground_contact(position + rotation * point, ground, dt);
        let mut contacts: Vec<_> = match &self.ground_points {
            Some(points) => points.iter().filter_map(contact).take(MAX_CONTACTS).collect(),
            None => {
                let half = self.body.dimension() + self.body.spec().collision_box_pad;
                BOX_CORNERS.map(|corner| half * corner).iter().filter_map(contact).collect()
            }
        };
        self.body.resolve_ground(&mut contacts);
        let count = contacts.len();
        self.body_contacts = contacts;
        count
    }

    /// The points of the body that meet the ground, in the body's frame, for a car whose own shape is known. Without them
    /// the corners of the body box stand in, which reach wider and lower than the shape of most cars.
    pub fn set_ground_points(&mut self, points: Vec<Vec3>) {
        self.ground_points = Some(points.into());
    }

    /// Body-ground observations from the latest tick, including material and pre-response velocity.
    pub fn body_contacts(&self) -> &[crate::rigid_body::GroundContact] {
        &self.body_contacts
    }

    /// Forgets the body-ground observations of the last tick. [`Vehicle::begin_body_step`] does it for a car; a host that moves
    /// the body some other way (a bike's body double, which only meets the ground when it lies) calls it at the start of its step,
    /// or the last contact of a fall would be read again, as a new impact, in every later step.
    pub fn clear_body_contacts(&mut self) {
        self.body_contacts.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{InputState, VehicleSpec};
    use std::cell::RefCell;

    #[derive(Default)]
    struct Queries(RefCell<Vec<(Vec3, f32)>>);

    impl Ground for Queries {
        fn hit(&self, origin: Vec3, _: Vec3, distance: f32) -> Option<crate::ground::GroundHit> {
            self.0.borrow_mut().push((origin, distance));
            None
        }
    }

    #[test]
    fn body_probes_use_the_vehicle_step_delta_at_normal_and_slowed_rates() {
        for dt in [crate::FIXED_STEP, 1.0 / 144.0, 1.0 / 576.0] {
            let mut car = Vehicle::new(VehicleSpec::example());
            car.body.position = Vec3::Y * 5.0;
            car.body.linear_velocity = Vec3::new(20.0, -8.0, 0.0);
            let actual = Queries::default();
            car.step(dt, &InputState::default(), &actual);

            // With no contacts, the final body pose is also the body-probe pose. Compare the adapter
            // to the body query contract, independently of the later wheel-probe queries.
            let expected = Queries::default();
            let half = car.body.dimension() + car.body.spec().collision_box_pad;
            for corner in BOX_CORNERS {
                let point = car.body.position + car.body.rotation() * (half * corner);
                car.body.ground_contact(point, &expected, dt);
            }
            let actual = actual.0.borrow();
            assert_eq!(&actual[..8], expected.0.borrow().as_slice(), "dt {dt}");
        }
    }

    /// Flat ground at y = 0.
    struct Flat;

    impl Ground for Flat {
        fn hit(&self, origin: Vec3, _: Vec3, distance: f32) -> Option<crate::ground::GroundHit> {
            let below = origin.y;
            (0.0..=distance).contains(&below).then_some(crate::ground::GroundHit {
                distance: below,
                normal: Vec3::Y,
                surface: crate::ground::SurfaceGrip::DEFAULT,
            })
        }
    }

    #[test]
    fn a_car_with_known_ground_points_meets_the_ground_with_those_and_not_with_its_box() {
        let mut car = Vehicle::new(VehicleSpec::example());
        let half = car.body.dimension();
        // The corners of the box are 5 cm in the ground; the car's own lowest point is 5 cm above it.
        car.body.position = Vec3::Y * (half.y - 0.05);
        let mut boxed = car.clone();
        assert_eq!(boxed.collide_body_with_ground(&Flat, crate::FIXED_STEP), 4);

        let low = Vec3::new(0.0, 0.1 - half.y, half.z);
        car.set_ground_points(vec![low, Vec3::Y * half.y]);
        assert_eq!(car.collide_body_with_ground(&Flat, crate::FIXED_STEP), 0);

        car.body.position.y -= 0.07;
        assert_eq!(car.collide_body_with_ground(&Flat, crate::FIXED_STEP), 1);
        assert!(car.body_contacts[0].local_arm.distance(low) < 1e-5);
    }
}

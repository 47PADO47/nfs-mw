//! A run whose world origin moves agrees with the same run without the move.

use blackbox_vehicle::bike::{Bike, BikeInput, BikeSpec, FRONT, REAR};
use blackbox_vehicle::{FIXED_STEP, Ground, GroundHit, InputState, SurfaceGrip, Vehicle, VehicleSpec};
use glam::{Quat, Vec3};

/// The plane through `point` with the unit `normal`.
#[derive(Clone, Copy)]
struct Plane {
    point: Vec3,
    normal: Vec3,
}

impl Plane {
    fn moved(self, delta: Vec3) -> Self {
        Self { point: self.point + delta, ..self }
    }
}

impl Ground for Plane {
    fn hit(&self, origin: Vec3, dir: Vec3, max_distance: f32) -> Option<GroundHit> {
        let denom = self.normal.dot(dir);
        if denom >= -1e-6 {
            return None;
        }
        let distance = self.normal.dot(self.point - origin) / denom;
        (distance >= 0.0 && distance <= max_distance).then_some(GroundHit {
            distance,
            normal: self.normal,
            surface: SurfaceGrip::DEFAULT,
        })
    }
}

fn worlds() -> [Plane; 2] {
    let flat = Plane { point: Vec3::ZERO, normal: Vec3::Y };
    // Rises 6 % forwards and 3 % to the right.
    let sloped = Plane { point: Vec3::ZERO, normal: Vec3::new(-0.03, 1.0, -0.06).normalize() };
    [flat, sloped]
}

/// Origin moves, as the step they happen before and the translation: one out and one back, plus a second one out.
const SHIFTS: [(usize, Vec3); 3] = [
    (90, Vec3::new(-512.0, 4.0, -1024.0)),
    (270, Vec3::new(1536.0, -8.0, 256.0)),
    (420, Vec3::new(-256.0, 4.0, -512.0)),
];
const STEPS: usize = 600;

/// Position (m), orientation (rad) and velocity (m/s) tolerances after 10 s. Rounding at these coordinates (a kilometre or so
/// out, a few metres up) is the only difference between the runs: they are not equal bit for bit.
const POSITION: f32 = 0.15;
const ANGLE: f32 = 0.005;
const VELOCITY: f32 = 0.05;

fn assert_close(a: (Vec3, Quat, Vec3), b: (Vec3, Quat, Vec3), what: &str) {
    assert!(a.0.distance(b.0) < POSITION, "{what}: position {} vs {}", a.0, b.0);
    assert!(a.1.angle_between(b.1) < ANGLE, "{what}: orientation {} vs {}", a.1, b.1);
    assert!(a.2.distance(b.2) < VELOCITY, "{what}: velocity {} vs {}", a.2, b.2);
}

#[test]
fn a_car_drives_the_same_with_and_without_origin_shifts() {
    let input = InputState { throttle: 0.5, steer: 0.08, ..Default::default() };
    for plane in worlds() {
        let mut plain = Vehicle::new(VehicleSpec::example());
        assert!(plain.place_on_ground(&plane, 0.0, 0.0, 5.0, 0.0));
        let mut shifted = plain.clone();
        let (mut world, mut total) = (plane, Vec3::ZERO);
        for step in 0..STEPS {
            for &(_, delta) in SHIFTS.iter().filter(|shift| shift.0 == step) {
                shifted.shift_origin(delta);
                world = world.moved(delta);
                total += delta;
            }
            plain.step(FIXED_STEP, &input, &plane);
            shifted.step(FIXED_STEP, &input, &world);
        }
        println!("car: drift {} m", plain.position().distance(shifted.position() - total));
        assert!(plain.speed() > 5.0, "the car did not drive: {}", plain.speed());
        assert_close(
            (plain.position(), plain.orientation(), plain.linear_velocity()),
            (shifted.position() - total, shifted.orientation(), shifted.linear_velocity()),
            "car",
        );
        for i in 0..4 {
            let (a, b) = (plain.wheel(i), shifted.wheel(i));
            assert!(a.position.distance(b.position - total) < POSITION, "wheel {i}");
        }
    }
}

#[test]
fn a_shift_moves_every_position_a_car_reports() {
    let delta = Vec3::new(-300.0, 20.0, 800.0);
    // On its wheels, then on its side with the body in the ground.
    for roll in [0.0, std::f32::consts::FRAC_PI_2] {
        let mut car = Vehicle::new(VehicleSpec::example());
        assert!(car.place_on_ground(&worlds()[0], 0.0, 0.0, 5.0, 0.0));
        car.place(car.position(), Quat::from_rotation_z(roll));
        car.step(FIXED_STEP, &InputState::default(), &worlds()[0]);
        let mut moved = car.clone();
        moved.shift_origin(delta);
        assert_eq!(moved.position(), car.position() + delta);
        assert_eq!(moved.linear_velocity(), car.linear_velocity());
        for i in 0..4 {
            assert_eq!(moved.wheel(i).position, car.wheel(i).position + delta);
            let hit = car.wheel_ground_hit(i).map(|(point, normal)| (point + delta, normal));
            assert_eq!(moved.wheel_ground_hit(i), hit);
        }
        assert_eq!(moved.body_contacts().len(), car.body_contacts().len());
        for (a, b) in car.body_contacts().iter().zip(moved.body_contacts()) {
            assert_eq!(b.point, a.point + delta);
        }
        let touching = car.body_contacts().len() + (0..4).filter(|&i| car.wheel_ground_hit(i).is_some()).count();
        assert!(touching > 0, "nothing to move at roll {roll}");
    }
}

#[test]
fn a_bike_rides_the_same_with_and_without_origin_shifts() {
    for plane in worlds() {
        let mut plain = Bike::new(BikeSpec::example());
        assert!(plain.place_on_ground(&plane, 0.0, 0.0, 2.0, 0.0));
        let mut shifted = plain.clone();
        let (mut world, mut total) = (plane, Vec3::ZERO);
        for step in 0..STEPS {
            for &(_, delta) in SHIFTS.iter().filter(|shift| shift.0 == step) {
                shifted.shift_origin(delta);
                world = world.moved(delta);
                total += delta;
            }
            let steer = match step < 120 {
                true => 0.0,
                false => 0.15,
            };
            let input = BikeInput { throttle: 0.35, steer, ..Default::default() };
            plain.step(FIXED_STEP, &input, &plane);
            shifted.step(FIXED_STEP, &input, &world);
        }
        println!("bike: drift {} m", plain.position().distance(shifted.position() - total));
        assert!(plain.forward_speed() > 5.0, "the bike did not ride: {}", plain.forward_speed());
        assert!(!plain.rider_off(), "the bike fell");
        assert_close(
            (plain.position(), plain.orientation(), plain.velocity()),
            (shifted.position() - total, shifted.orientation(), shifted.velocity()),
            "bike",
        );
        for i in [FRONT, REAR] {
            let (a, b) = (plain.wheel(i), shifted.wheel(i));
            assert!(a.contact.distance(b.contact - total) < POSITION, "wheel {i}");
        }
    }
}

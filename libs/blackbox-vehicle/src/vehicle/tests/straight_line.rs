//! The straight-line rules leave ordinary driving alone once they are cleared.

use glam::Vec3;

use super::super::{SimpleChassisConfig, StraightLineConfig, Vehicle, VehicleSpec};
use crate::{FlatGround, InputState};

fn drive(mut car: Vehicle, mut check: impl FnMut(usize, &Vehicle)) {
    let ground = FlatGround::new(0.0);
    car.place_on_ground(&ground, 0.0, 0.0, 5.0, 0.0);
    for step in 0..1200_usize {
        let phase = step as f32 / 60.0;
        let input = InputState {
            throttle: if step % 400 < 320 { 1.0 } else { 0.0 },
            brake: if step % 400 >= 360 { 1.0 } else { 0.0 },
            steer: if step < 240 { 0.0 } else { (phase * 1.3).sin() },
            handbrake: if (500..530).contains(&step) { 1.0 } else { 0.0 },
            nos: (300..360).contains(&step),
            ..Default::default()
        };
        car.step(1.0 / 60.0, &input, &ground);
        check(step, &car);
    }
}

fn bits(car: &Vehicle) -> [u32; 12] {
    let Vec3 { x, y, z } = car.position();
    let [a, b, c, d] = car.orientation().to_array();
    let velocity = car.linear_velocity();
    let rpm = car.powertrain().rpm();
    [x, y, z, a, b, c, d, velocity.x, velocity.y, velocity.z, rpm, car.gear() as f32].map(f32::to_bits)
}

#[test]
fn cleared_event_rules_leave_ordinary_driving_bit_identical() {
    let simple = SimpleChassisConfig {
        ride_extra: [0.0; 3],
        steering_range: [45.0, 25.0],
        landing_angular_retention: Vec3::ONE,
    };
    for chassis in [None, Some(simple)] {
        let mut ordinary = Vehicle::new(VehicleSpec::example());
        ordinary.set_simple_chassis(chassis);
        ordinary.set_simple_tires(chassis.is_some());
        let mut cleared = ordinary.clone();
        let mut event = ordinary.clone();
        let rules = StraightLineConfig {
            lateral_grip: 3.0,
            traction: 1.1,
            min_downforce: 1.5,
            yaw_assist: 0.1,
            yaw_torque: 1.6,
        };
        for car in [&mut cleared, &mut event] {
            car.set_straight_line(Some(rules));
            car.set_computer_drag(true);
        }
        cleared.set_straight_line(None);
        cleared.set_computer_drag(false);
        let mut expected = Vec::new();
        drive(ordinary, |_, car| expected.push(bits(car)));
        drive(cleared, |step, car| assert_eq!(bits(car), expected[step], "step {step}"));
        let mut differs = false;
        drive(event, |step, car| differs |= bits(car) != expected[step]);
        assert!(differs, "the drive must reach the rules under test");
    }
}

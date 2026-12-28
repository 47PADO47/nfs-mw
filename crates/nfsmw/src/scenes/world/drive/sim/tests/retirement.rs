use super::*;
use blackbox_vehicle::rigid_body::BodyState;

#[test]
fn destroyed_sleep_adapter_excludes_the_player_and_keeps_a_supported_live_npc_awake() {
    let ground = FlatGround::new(0.0);
    for player in [true, false] {
        let mut car = sim();
        let mut spec = car.vehicle.spec().clone();
        spec.body.sleep_velocity = 1.0;
        car.vehicle.set_spec(spec);
        if !player {
            car.configure_ai();
        }
        assert!(car.place(&ground, Spawn { position: Vec3::ZERO, heading: 0.0 }));
        for _ in 0..180 {
            car.step(&DriveInput::default(), &ground, None);
            car.finish_retirement_contacts();
        }
        assert!(car.telemetry().wheels_on_ground > 2);
        assert_eq!(car.body().state, BodyState::Awake);
        car.set_destroyed_non_player(true);
        for _ in 0..240 {
            car.step(&DriveInput::default(), &ground, None);
            car.finish_retirement_contacts();
        }
        let expected = match player {
            true => BodyState::Awake,
            false => BodyState::Asleep,
        };
        assert_eq!(car.body().state, expected);
    }
}

#[test]
fn a_parked_car_stops_comes_to_rest_without_its_brake_lamps_and_can_drive_off() {
    let ground = FlatGround::new(0.0);
    let mut car = sim();
    car.configure_traffic();
    assert!(car.place(&ground, Spawn { position: Vec3::ZERO, heading: 0.0 }));
    let run = |car: &mut CarSim, input: DriveInput, steps: usize| {
        for _ in 0..steps {
            car.step(&input, &ground, None);
            car.finish_retirement_contacts();
        }
    };
    let brake = DriveInput { brake: 1.0, ..Default::default() };
    run(&mut car, DriveInput::default(), 60);
    car.body_mut().wake();
    car.body_mut().linear_velocity.z = 15.0;
    car.set_parked(true);
    let mut lit = 0.0f32;
    for _ in 0..1200 {
        run(&mut car, brake, 1);
        lit = lit.max(car.lamp_brake());
    }
    assert_eq!(lit, 1.0, "the lamps are on while it brakes");
    assert_eq!(car.body().state, BodyState::Asleep);
    assert_eq!(car.lamp_brake(), 0.0);
    car.set_parked(false);
    run(&mut car, DriveInput { throttle: 1.0, ..Default::default() }, 360);
    assert!(car.velocity().length() > 1.0, "{}", car.velocity());
}

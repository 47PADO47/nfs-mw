use super::super::helpers::HeliFloor;
use super::super::tests::{sensed, view};
use super::*;

#[test]
fn an_airborne_helicopter_tracks_current_heat_tuning_without_refilling() {
    use nfsmw_data::pursuit::LevelTuning;
    let row = LevelTuning {
        front_los: 151.0,
        rear_los: 151.0,
        heli_los: 333.0,
        speed_reaction: 0.1,
        evade_timeout: 120.0,
        hidden_multiplier: 4.0,
        heli_fuel: 999.0,
        heli_gap: 180.0,
        search_heli_chance: 4.0,
        roadblock_chance: 40.0,
        spike_chance: 80.0,
        search_roadblock_radius: 4321.0,
        search_roadblock_chance: 20.0,
        search_city_mph: 60.0,
        search_highway_mph: 100.0,
        bust_speed_kmh: 35.0,
    };
    let mut police = chase(4);
    police.set_level_tuning(vec![row; 10]);
    police.heli = Some(Helicopter::spawn(Vec3::new(-100.0, 40.0, 0.0), 0.0, Default::default()));
    police.heli.as_mut().unwrap().fuel = 4.0;
    police.heat.as_mut().unwrap().raise_to(5.0);
    police
        .think_helicopter(crate::scenes::world::drive::STEP, true, &view(10.0), sensed(true), &|_, _| true, &|_| None);
    let heli = police.heli.as_ref().unwrap();
    assert_eq!(heli.tuning.line_of_sight, 333.0);
    assert_eq!(heli.tuning.search_radius, 4321.0);
    assert!(heli.tuning.skid_hit);
    assert!(heli.fuel <= 4.0);
    assert_eq!(heli.tuning.fuel_time, 60.0, "the original tank capacity remains the spawn capacity");
}

#[test]
fn a_testing_heat_drop_cuts_the_fuel_to_the_lower_levels_tank() {
    let mut police = chase(5);
    police.heli = Some(Helicopter::spawn(Vec3::new(-100.0, 40.0, 0.0), 0.0, Default::default()));
    police.heli_plan.level = police.level().unwrap();
    police.heli.as_mut().unwrap().fuel = 300.0;
    let step = crate::scenes::world::drive::STEP;
    police.think_helicopter(step, true, &view(10.0), sensed(true), &|_, _| true, &|_| None);
    assert!(police.heli.as_ref().unwrap().fuel > 290.0, "no change while the heat holds");
    police.heat = Some(blackbox_pursuit::Heat::new(1.0, 10.0));
    police.think_helicopter(step, true, &view(10.0), sensed(true), &|_, _| true, &|_| None);
    let heli = police.heli.as_ref().unwrap();
    let tank = crate::settings::helicopter::vanilla::FUEL_HEAT[0];
    assert!(heli.fuel <= tank, "{} s left after the drop to heat 1", heli.fuel);
    assert_eq!(heli.tuning.fuel_time, tank);
    police.heat = Some(blackbox_pursuit::Heat::new(5.0, 10.0));
    police.think_helicopter(step, true, &view(10.0), sensed(true), &|_, _| true, &|_| None);
    assert!(police.heli.as_ref().unwrap().fuel <= tank, "climbing again does not refill it");
}

#[test]
fn drawing_interpolates_poses_without_changing_physics_telemetry() {
    let mut police = chase(5);
    police.heli = Some(Helicopter::spawn(Vec3::X * 10.0, 0.0, Default::default()));
    police.heli_plan.previous = Some((Vec3::ZERO, Quat::IDENTITY));
    for (alpha, expected) in [(0.0, 0.0), (0.25, 2.5), (0.5, 5.0), (1.0, 10.0)] {
        police.set_heli_alpha(alpha);
        assert!((police.helicopter_pose().unwrap().0.x - expected).abs() < 1e-5);
        assert_eq!(police.helicopter_motion().unwrap().0.x, 10.0);
    }
}

fn chase(level: u32) -> Police {
    let mut police = Police::default();
    police.begin(level);
    police
}

#[test]
fn slow_motion_crosses_heat_and_debits_support_on_the_fourth_tick() {
    let mut police = chase(4);
    let step = crate::scenes::world::drive::STEP * 0.25;
    police.heat.as_mut().unwrap().raise_to(4.99999);
    let initial_wait = police.heli_wait;
    let initial_support = police.support_timer;
    for _ in 0..3 {
        police.update(step, true, &view(10.0), sensed(true));
        assert_eq!(police.level(), Some(4));
        assert_eq!(police.heli_wait, initial_wait);
        assert_eq!(police.support_timer, initial_support);
    }
    police.update(step, true, &view(10.0), sensed(true));
    assert_eq!(police.level(), Some(5));
    assert_eq!(police.heli_wait, initial_wait - 4.0 * step);
    assert_eq!(police.support_timer, initial_support - 4.0 * step);
    assert_eq!(police.pursuit_time, 4.0 * step);
}

#[test]
fn flight_samples_the_current_speed_on_its_eighth_tick() {
    let mut police = flying(false);
    let step = crate::scenes::world::drive::STEP;
    let tick =
        |police: &mut Police, dt| police.think_helicopter(dt, true, &view(0.0), sensed(true), &|_, _| true, &|_| None);
    tick(&mut police, step);
    let fuel = police.helicopter_status().unwrap().fuel_secs;
    for _ in 0..7 {
        tick(&mut police, step);
        assert_eq!(police.helicopter_status().unwrap().fuel_secs, fuel);
    }
    tick(&mut police, step * 0.25);
    assert_eq!(police.helicopter_status().unwrap().fuel_secs, fuel - 2.0 * step);
}

#[test]
fn losing_the_line_ends_contact_before_the_cone_stops_tracking() {
    let mut police = flying(false);
    let mut sample = |clear: bool| {
        let mut input = sensed(false);
        input.hidden_from_heli = !clear;
        for _ in 0..8 {
            police.think_helicopter(1.0 / 64.0, true, &view(0.0), input, &|_, _| clear, &|_| None);
        }
        (police.helicopter_sight_age(), police.helicopter_tracking(), police.helicopter_sees())
    };
    assert_eq!(sample(true), (99.125, false, false));
    assert_eq!(sample(true), (-0.25, true, true));
    assert_eq!(sample(false), (-0.125, true, true));
    assert_eq!(sample(false), (0.0, true, true));
    assert_eq!(sample(false), (0.125, true, false));
    assert_eq!(sample(false), (0.25, true, false));
    assert_eq!(sample(false), (0.375, false, false));
}

/// A chase that has lasted long enough, with the first wait spent.
fn ready(level: u32) -> Police {
    let mut police = chase(level);
    police.heli_wait = 0.0;
    police.pursuit_time = 1000.0;
    police
}

#[test]
fn the_helicopter_waits_for_its_timer_and_the_minimum_support_delay() {
    let mut police = chase(5);
    assert_eq!(police.heli_ask(5, 0.9), Ask::No, "the 10 s timer has not run out");
    police.heli_wait = 0.0;
    assert_eq!(police.heli_ask(5, 0.9), Ask::No, "heat 5 asks 35 s of chase first");
    police.pursuit_time = 36.0;
    assert_eq!(police.heli_ask(5, 0.9), Ask::Allowed);
}

#[test]
fn one_helicopter_at_a_time_and_none_while_one_is_on_its_way() {
    let mut police = ready(5);
    police.queue_helicopter(Spawn { position: Vec3::ZERO, heading: 0.0 });
    assert_eq!(police.heli_ask(5, 0.9), Ask::No);
    police.try_join(&PlayerView {
        nos_input: false,
        nitrous_boost: 0.0,
        velocity: (Vec3::X) * (0.0),
        position: Vec3::ZERO,
        forward: Vec3::X,
        speed: 0.0,
        nitrous: 0.0,
    });
    assert!(police.helicopter_present());
    assert_eq!(police.heli_ask(5, 0.9), Ask::No);
}

#[test]
fn a_busted_player_is_not_chased_by_a_new_helicopter() {
    let mut police = ready(5);
    police.start_bust(0.0);
    assert_eq!(police.heli_ask(5, 0.9), Ask::No);
}

#[test]
fn losing_the_cops_arms_the_search_roll_once_and_a_low_roll_forces_the_helicopter() {
    let mut police = ready(5);
    police.update(1.0, true, &view(10.0), sensed(true));
    for _ in 0..240 {
        police.update(0.05, true, &view(10.0), sensed(false));
    }
    assert_eq!(police.cooldown_status(), CooldownStatus::CoolDown);
    assert!(police.heli_plan.search_armed, "the meter appeared");
    assert_eq!(police.heli_ask(5, 0.03), Ask::Forced, "3 percent is under the 4 of heat 5");
    assert!(police.heli_search_call(), "the quadrant call is due");
    assert!(!police.heli_plan.search_armed, "the roll is spent");
}

#[test]
fn the_chase_coming_back_disarms_the_search_roll() {
    let mut police = ready(5);
    police.update(1.0, true, &view(10.0), sensed(true));
    for _ in 0..240 {
        police.update(0.05, true, &view(10.0), sensed(false));
    }
    for _ in 0..80 {
        police.update(0.05, true, &view(10.0), sensed(true));
    }
    assert_eq!(police.cooldown_status(), CooldownStatus::InitialChase);
    assert!(!police.heli_plan.search_armed);
}

#[test]
fn a_high_roll_leaves_the_helicopter_to_the_wave() {
    let mut police = ready(5);
    police.heli_plan.search_armed = true;
    assert_eq!(police.heli_ask(5, 0.5), Ask::Allowed);
    assert!(!police.heli_search_call());
    assert_eq!(police.heli_ask(5, 0.0), Ask::Allowed, "the roll is made only once per loss of contact");
}

#[test]
fn heat_one_to_three_have_no_search_spawn() {
    let mut police = ready(3);
    police.heli_plan.search_armed = true;
    assert_eq!(police.heli_ask(3, 0.0), Ask::Allowed, "a zero chance never forces it");
}

#[test]
fn a_breaker_destroys_the_helicopter_and_the_next_one_waits() {
    let mut police = ready(5);
    police.queue_helicopter(Spawn { position: Vec3::ZERO, heading: 0.0 });
    police.try_join(&PlayerView {
        nos_input: false,
        nitrous_boost: 0.0,
        velocity: (Vec3::X) * (0.0),
        position: Vec3::ZERO,
        forward: Vec3::X,
        speed: 0.0,
        nitrous: 0.0,
    });
    police.helicopter_destroyed();
    assert!(!police.helicopter_present());
    assert_eq!(police.heli_wait, 180.0, "heat 5 waits 180 s");
    assert_eq!(police.heli_ask(5, 0.9), Ask::No);
}

/// A heat 5 chase with a helicopter in the air and its placeholder destruction points (1 to 10) in the table.
fn flying(fixes: bool) -> Police {
    let mut police = ready(5);
    police.set_rep_table(nfsmw_data::pursuit::RepTable {
        rates: vec![],
        destroy: vec![("copheli".to_owned(), (1..=10).collect())],
    });
    police.set_pursuit_options(crate::settings::PursuitOptions { bounty_fixes: fixes, ..Default::default() });
    police.queue_helicopter(Spawn { position: Vec3::ZERO, heading: 0.0 });
    police.try_join(&PlayerView {
        nos_input: false,
        nitrous_boost: 0.0,
        velocity: Vec3::ZERO,
        position: Vec3::ZERO,
        forward: Vec3::X,
        speed: 0.0,
        nitrous: 0.0,
    });
    police
}

#[test]
fn a_downed_helicopter_counts_as_a_takedown_with_its_placeholder_points() {
    let mut police = flying(false);
    police.helicopter_destroyed();
    assert_eq!(police.cops_destroyed(), 1);
    assert_eq!(police.cost_to_state(), 2000 + 5000, "its spawn and its wreck");
    let takedown = police.last_takedown().unwrap();
    assert_eq!((takedown.car.as_str(), takedown.points), ("copheli", 6), "heat 5 reads entry 5");
    assert_eq!(takedown.line_car, "copheli", "the original has no line for it");
}

#[test]
fn the_bounty_fixes_pay_a_downed_helicopter_with_the_federal_line() {
    let mut police = flying(true);
    police.helicopter_destroyed();
    let takedown = police.last_takedown().unwrap();
    assert_eq!(takedown.points, 100_000);
    assert_eq!(takedown.line_car, "copsporthench");
    assert_eq!(police.rep_destroyed_points(), 100_000);
}

#[test]
fn the_status_tells_fuel_sight_and_mode_for_the_speech() {
    let mut police = ready(5);
    assert!(police.helicopter_status().is_none());
    police.queue_helicopter(Spawn { position: Vec3::ZERO, heading: 0.0 });
    police.try_join(&PlayerView {
        nos_input: false,
        nitrous_boost: 0.0,
        velocity: (Vec3::X) * (0.0),
        position: Vec3::ZERO,
        forward: Vec3::X,
        speed: 0.0,
        nitrous: 0.0,
    });
    let status = police.helicopter_status().expect("flying");
    assert_eq!(status.mode, HeliMode::Following);
    assert_eq!(status.fuel_secs, 90.0, "heat 5's tank");
    assert_eq!(status.fuel_fraction, 1.0);
    assert_eq!(status.health, 1.0);
}

#[test]
fn a_helicopter_out_of_play_is_removed_at_once_and_the_next_one_waits() {
    let mut police = chase(5);
    police.set_ground_sight_age(-0.25);
    let mut heli = Helicopter::spawn(Vec3::new(-900.0, 40.0, 0.0), 0.0, Default::default());
    heli.age = blackbox_pursuit::respawn::NEVER_SEEN_SECS + 1.0;
    police.heli = Some(heli);
    police.heli_wait = 0.0;
    police
        .think_helicopter(crate::scenes::world::drive::STEP, true, &view(10.0), sensed(true), &|_, _| true, &|_| None);
    assert!(!police.helicopter_present(), "removed, not sent on an exit flight");
    assert_eq!(police.heli_wait, 180.0, "heat 5 waits 180 s for the next one");
}

fn distant_helicopter() -> Police {
    let mut police = chase(5);
    police.set_pursuit_options(crate::settings::PursuitOptions { enhanced: true, ..Default::default() });
    police.queue_helicopter(Spawn { position: Vec3::new(-900.0, 40.0, 0.0), heading: 0.0 });
    police.try_join(&view(0.0));
    police.heli.as_mut().unwrap().age = blackbox_pursuit::respawn::NEVER_SEEN_SECS + 1.0;
    police.set_ground_sight_age(0.0);
    police
}

#[test]
fn enhanced_air_support_can_catch_up_from_beyond_the_recycle_distance() {
    use crate::scenes::world::{drive::STEP, space};
    let mut police = distant_helicopter();
    let mut player = view(60.0);
    player.forward = space::to_render(Vec3::X.to_array());
    player.velocity = player.forward * player.speed;
    for tick in 0..(32 * 60) {
        let at = Vec3::X * (tick as f32 * STEP * player.speed);
        player.position = space::to_render(at.to_array());
        police.set_ground_sight_age(-0.25);
        police.update_in_world(STEP, true, &player, sensed(true), &|_, _| false, &|_| None);
        let heli = police.heli.as_ref().expect("ground units keep the helicopter assigned");
        assert!(!heli.sight.visible());
        if heli.body.position.distance(at) < 150.0 {
            assert!(heli.fuel < 80.0, "the retained helicopter keeps using its own fuel");
            return;
        }
    }
    panic!("air support never closed the gap");
}

#[test]
fn the_distance_rule_resumes_on_loss_of_ground_contact_or_disabling_limits() {
    use crate::scenes::world::drive::STEP;
    for disable in [false, true] {
        let mut police = distant_helicopter();
        police.update(STEP, true, &view(0.0), sensed(true));
        assert!(police.helicopter_present(), "zero age is current contact");
        if disable {
            police.set_pursuit_options(Default::default());
        }
        if !disable {
            police.set_ground_sight_age(STEP);
        }
        assert!(police.is_perp_in_sight(), "the shared grace is still active");
        police.update(STEP, true, &view(0.0), sensed(false));
        assert!(!police.helicopter_present());
        assert_eq!(police.heli_wait, 180.0);
    }
}

#[test]
fn ground_reports_cannot_hold_an_exiting_or_destroyed_helicopter() {
    use crate::scenes::world::drive::STEP;
    let mut empty = distant_helicopter();
    empty.heli.as_mut().unwrap().fuel = 0.0;
    empty.update(STEP, true, &view(0.0), sensed(true));
    assert!(!empty.helicopter_present());
    let mut ended = distant_helicopter();
    ended.end(blackbox_pursuit::EndReason::Evaded);
    ended.update(STEP, false, &view(0.0), sensed(true));
    assert!(!ended.helicopter_present());
    let mut destroyed = distant_helicopter();
    destroyed.helicopter_destroyed();
    assert!(!destroyed.helicopter_present());
    assert_eq!(destroyed.heli_wait, 180.0);
}

#[test]
fn a_helicopter_just_sent_far_behind_waits_for_its_spawn_timer() {
    // A searching helicopter outrun in the cool-down: far and out of view, but the cop manager keeps it until its spawn
    // timer allows (`CanRespawn`, 10 s when it never stood where it may not be recycled).
    let mut police = chase(5);
    police.heli = Some(Helicopter::spawn(Vec3::new(-900.0, 40.0, 0.0), 0.0, Default::default()));
    police
        .think_helicopter(crate::scenes::world::drive::STEP, true, &view(10.0), sensed(false), &|_, _| true, &|_| None);
    assert!(police.helicopter_present(), "kept while its spawn timer runs");
}

#[test]
fn a_far_helicopter_in_the_cameras_view_stays() {
    let mut police = chase(5);
    police.heli = Some(Helicopter::spawn(Vec3::new(-900.0, 40.0, 0.0), 0.0, Default::default()));
    police.set_heli_camera(Some(blackbox_pursuit::helicopter::camera::Camera {
        position: Vec3::new(5.0, 3.0, 0.0),
        forward: Vec3::NEG_X,
        velocity: Vec3::ZERO,
    }));
    police
        .think_helicopter(crate::scenes::world::drive::STEP, true, &view(10.0), sensed(true), &|_, _| true, &|_| None);
    let heli = police.helicopter_status().expect("still flying");
    assert_ne!(heli.mode, HeliMode::Leaving, "and not turned round to leave by distance");
}

#[test]
fn a_ground_sighting_guides_the_helicopter_over_a_rise_with_either_fleet_limit() {
    use crate::scenes::world::{drive::STEP, space};
    use crate::settings::PursuitOptions;
    use blackbox_roads::{HeliSheet, HeliTriangle};
    use glam::Vec2;

    let approach = |enhanced, expected_scale| {
        let mut police = Police::default();
        police.set_pursuit_options(PursuitOptions {
            enhanced,
            wave_percent: 300,
            max_active_cops: 32,
            ..Default::default()
        });
        police.begin(5);
        assert_eq!(police.wave_scale(), expected_scale);
        // The flight corridor rises across the spawn. The car is already
        // beyond it and travelling at 270 km/h with ground units in contact.
        let sheet = HeliSheet::new(vec![HeliTriangle {
            plane: [Vec2::new(-40.0, 260.0), Vec2::new(40.0, 260.0), Vec2::new(0.0, 220.0)],
            height: [21.0, 21.0, 45.0],
        }]);
        police.set_heli_sheet(HeliFloor::new(Some(sheet), None));
        police.queue_helicopter(Spawn { position: Vec3::new(-250.0, 20.0, 0.0), heading: std::f32::consts::PI });
        let mut player = view(75.0);
        player.forward = space::to_render(Vec3::X.to_array());
        player.velocity = player.forward * player.speed;
        let mut gaps = Vec::new();
        for tick in 0..900 {
            let at = Vec3::X * (tick as f32 * STEP * player.speed);
            player.position = space::to_render(at.to_array());
            police.set_ground_sight_age(-0.25);
            police.update_in_world(STEP, true, &player, sensed(true), &|_, _| false, &|_| None);
            let heli = police.heli.as_ref().expect("the helicopter should still be approaching");
            assert_eq!(heli.mode, Mode::Follow);
            gaps.push(heli.body.position.distance(at));
        }
        assert!(gaps[899] < gaps[599], "the helicopter must be gaining after ten seconds");
        assert!(gaps[899] < 250.0, "gap after fifteen seconds: {}", gaps[899]);
        gaps
    };
    assert_eq!(approach(false, 1.0), approach(true, 3.0));
}

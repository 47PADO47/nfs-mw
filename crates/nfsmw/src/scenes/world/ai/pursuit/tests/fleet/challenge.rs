//! Challenge opening units, from the script's ordered markers through admission.

use super::*;
use crate::scenes::world::drive::STEP;
use nfsmw_data::gameplay::{ChallengeCops, Placement, world_heading};

fn opening() -> ChallengeCops {
    let points = [100.0, 60.0].map(|z| Placement { position: Vec3::new(2.0, 0.0, z), heading_deg: 0.0 }).to_vec();
    ChallengeCops { model: "marker_cop".into(), points }
}

fn waiting() -> TrafficWorld {
    let mut world = world();
    let row = HeatRow { time_between_first_four_spawns: 10.0, ..wave() };
    world.start_pursuit(1, vec![row], player());
    world.queue_challenge_cops(&opening());
    world
}

fn step(world: &mut TrafficWorld) {
    let focus = player_at(0.0, 0.0);
    let (collision, surfaces) = (floor(), SurfaceTable::default());
    world.tick_pursuit(STEP, focus, &collision, &surfaces);
    world.service_spawn_requests(focus, &collision, &surfaces);
}

#[test]
fn marker_requests_wait_for_their_model_then_join_at_rest_in_order() {
    let mut world = waiting();
    for _ in 0..12 {
        step(&mut world);
    }
    assert!(world.cars.is_empty(), "the generic opening must wait for the requested cars");
    assert_eq!(world.cop_requests_waiting(), 2);
    world.add_cop_model(cop_model(&mut renderer(), "marker_cop", player()));
    step(&mut world);
    assert!(world.cars.is_empty(), "the manager is between passes");
    step(&mut world);
    assert_eq!(world.cop_requests_waiting(), 0);
    assert_eq!(world.cars.len(), 2);
    for (car, point) in world.cars.iter().zip(opening().points) {
        assert!(car.is_cop());
        assert_eq!(car.name, "marker_cop");
        assert!(horizontal(car.physics_position(), point.position) < 0.01);
        assert!(car.speed().abs() < 0.01);
    }
    let pursuit = world.pursuit.as_ref().unwrap();
    assert!(pursuit.opening.is_none());
    assert_eq!((pursuit.involved, pursuit.spawn_timer), (2, 10.0));
}

#[test]
fn failed_challenge_models_release_the_wave_and_ended_challenges_clear_the_queue() {
    let mut world = waiting();
    world.cop_model_failed("MARKER_COP");
    assert_eq!(world.cop_requests_waiting(), 0);
    assert!((0..30).any(|_| {
        step(&mut world);
        world.cars.iter().any(|car| car.name == "copx")
    }));
    let mut world = waiting();
    world.stop_pursuit();
    assert_eq!(world.cop_requests_waiting(), 0);
}

#[test]
fn blocked_markers_wait_without_replacing_the_cars_that_already_joined() {
    let mut world = waiting();
    world.add_cop_model(cop_model(&mut renderer(), "marker_cop", player()));
    let (collision, surfaces) = (floor(), SurfaceTable::default());
    world.service_spawn_requests(player_at(100.0, 0.0), &collision, &surfaces);
    assert_eq!(world.cop_requests_waiting(), 1);
    assert_eq!(world.cars.len(), 1);
    let first = world.cars[0].key();
    world.service_spawn_requests(player_at(0.0, 0.0), &collision, &surfaces);
    assert_eq!(world.cop_requests_waiting(), 0);
    assert_eq!(world.cars.len(), 2);
    assert_eq!(world.cars[0].key(), first);
}

#[test]
fn marker_order_is_visible_to_determinism_before_placement() {
    let mut world = waiting();
    let hash = |world: &TrafficWorld| {
        let mut hash = crate::scenes::world::StateHasher::default();
        world.hash_into(&mut hash);
        hash.finish()
    };
    let expected = hash(&world);
    world.cancel_cop_spawns();
    let mut reversed = opening();
    reversed.points.reverse();
    world.queue_challenge_cops(&reversed);
    assert_ne!(hash(&world), expected);
}

#[test]
#[ignore = "requires installed gameplay, vehicles, city roads and collision"]
fn installed_challenge_fleet_uses_the_finales_six_markers_before_reinforcements() {
    use crate::input::ActionState;
    use crate::scenes::world::{DriveOptions, Options, WorldScene};
    use crate::viewer::Scene;
    use game_install::GameDir;

    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("NFSMW_GAME_DIR")).unwrap();
    let data = nfsmw_data::gameplay::cached(&dir).unwrap();
    let race = data.race_named("race_bin_01/epic_pursuit").unwrap();
    let opening = race.params.challenge_cops.as_ref().unwrap();
    let at = space::to_render(race.start.unwrap().position.to_array());
    let mut scene = WorldScene::open(
        &dir,
        Options {
            at: Some([at.x, at.y]),
            height: 40.0,
            heading: 0.0,
            pitch: -15.0,
            fog_distance: 1500.0,
            wait_for_load: true,
            drive: Some(DriveOptions { car: "COBALTSS".into(), script: None }),
        },
    )
    .unwrap();
    let mut renderer = NullBackend::new(crate::settings::test_caps::native());
    scene.init(&mut renderer).unwrap();
    let input = ActionState::default();
    for _ in 0..2000 {
        scene.update(&mut renderer, &input, STEP);
        if scene.ready() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(scene.ready());
    use crate::career::{Career, CareerData, CareerHandle, FINAL_PRESET};
    use crate::scenes::world::RaceOptions;
    let handle = CareerHandle::default();
    let catalog = CareerData::cached(&dir).unwrap();
    assert!(race.story.special_setup);
    let tables = nfsmw_data::car::CarTables::load(&dir).unwrap();
    let expected = tables.preset(FINAL_PRESET).unwrap();
    let mut career = Career::new("Final", catalog.clone(), &Default::default()).unwrap();
    career.settings.stage = 1;
    handle.set(career);
    scene.set_career(handle.clone(), None);
    assert!(scene.last_car.eq_ignore_ascii_case("COBALTSS"));
    scene.start_race(&race.name, RaceOptions { career: true, ..Default::default() }).unwrap();
    let mut placed = 0;
    for _ in 0..600 {
        scene.update(&mut renderer, &input, STEP);
        let world = scene.traffic.as_ref().unwrap();
        for car in world.cars.iter().filter(|c| c.is_cop()).skip(placed) {
            let point = opening.points[placed];
            let position = car.physics_position();
            let forward = car.physics_forward();
            let speed = car.speed();
            println!(
                "opening-sample {}",
                serde_json::json!({"position":position.to_array(),"forward":forward.to_array(),"speed":speed})
            );
            assert!(car.name.eq_ignore_ascii_case(&opening.model));
            assert!(horizontal(position, point.position) < 0.05, "{position:?} != {:?}", point.position);
            assert!(forward.dot(world_heading(point.heading_deg)) > 0.99);
            assert!(speed.abs() < 0.1);
            placed += 1;
        }
        if placed == opening.points.len() {
            break;
        }
        if world.cop_requests_waiting() > 0 {
            crate::scenes::world::ai::models::load_requested(&mut scene, &mut renderer, false, true);
        }
    }
    assert!(scene.last_car.eq_ignore_ascii_case(&expected.car_type_name), "{}", scene.last_car);
    let bytes = handle.with(|career| career.profile_bytes()).unwrap();
    let saved = Career::from_profile_bytes("Final", &bytes, catalog).unwrap();
    let id = saved.settings.car_handle;
    let owned = saved.stable.car_by_handle(id).expect("awarded car after reload");
    assert_eq!(owned.vehicle_key, expected.vehicle_key as u32);
    assert_eq!(saved.stable.owned_preset_handle(blackbox_hash::bstring_hash(FINAL_PRESET)), Some(id));
    assert!(saved.settings.flags.contains(nfsmw_career::settings::Flags::E3_CAR_GIVEN));
    println!(
        "final handoff {} handle={id} levels={:?}",
        scene.last_car,
        saved.stable.customization_for_handle(id).unwrap().performance()
    );
    let world = scene.traffic.as_ref().unwrap();
    assert_eq!(placed, 6, "{}", world.pursuit_status());
    assert_eq!(world.cop_requests_waiting(), 0);
    let pursuit = world.pursuit.as_ref().unwrap();
    assert_eq!((pursuit.heat, pursuit.involved), (6, 6));
    assert_eq!((pursuit.budget.required(), pursuit.backup().trigger), (30, 2));
    assert_eq!(pursuit.backup().call_timer, 90.0);
    assert_eq!(pursuit.spawn_timer, pursuit.row().unwrap().time_between_cop_spawns);
    scene.close(&mut renderer);
}

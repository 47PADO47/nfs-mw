//! Opponents draw the player's enhanced trail with their own nitrous.

use blackbox_render::EffectLayer;
use glam::Vec3;

use super::super::super::racer::installed_tests::{FRAME_FOR_LOADERS, loaded_world_for};
use super::{AiCar, CARS, TrafficWorld, choose};
use crate::input::ActionState;
use crate::scenes::world::car_light_flares::FlareView;
use crate::scenes::world::drive::STEP;
use crate::settings::TailTrailStyle;
use crate::viewer::Scene;

#[test]
fn a_car_keeps_its_trail_when_a_nearer_one_starts_to_burn() {
    let mut ranks: Vec<_> = (0..CARS).map(|car| Some((false, 50.0 + car as f32))).collect();
    ranks.push(Some((true, 1.0)));
    ranks.push(None);
    assert_eq!(choose(&ranks), (0..CARS).collect::<Vec<_>>());
    ranks[3] = None;
    assert!(choose(&ranks).contains(&CARS), "a free place goes to the next car");
    assert_eq!(choose(&[Some((true, 9.0)), Some((true, 2.0))]), [1, 0]);
}

/// The ribbon vertices `car` draws for a camera behind it.
fn ribbons(car: &AiCar) -> EffectLayer {
    let pose = car.render_pose(1.0).transform();
    let camera = pose.transform_point3(Vec3::new(-8.0, 0.0, 2.0));
    let forward = (pose.w_axis.truncate() - camera).normalize();
    let mut layer = EffectLayer::default();
    car.smooth_trails(1.0, FlareView { glare: 0.0, camera, forward, fov_degrees: 55.0, height: 1080 }, &mut layer);
    layer
}

#[test]
#[ignore = "needs the installed game (NFSMW_GAME_DIR)"]
fn installed_opponents_draw_the_players_trail_with_their_own_nitrous() {
    let (mut scene, mut renderer) = loaded_world_for("BMWM3GTRE46");
    let input = ActionState::default();
    scene.queue_race(
        "16.1.1".into(),
        crate::scenes::world::race::RaceOptions {
            opponents: Some(6),
            difficulty: Some(100),
            traffic: Some(0),
            heat: Some(0),
            ..Default::default()
        },
    );
    for _ in 0..20_000 {
        scene.update(&mut renderer, &input, STEP);
        if scene.traffic.as_ref().is_some_and(|traffic| traffic.racers().count() == 6) {
            break;
        }
        std::thread::sleep(FRAME_FOR_LOADERS);
    }
    let traffic: &mut TrafficWorld = scene.traffic.as_mut().unwrap();
    assert_eq!(traffic.racers().count(), 6);
    traffic.alpha = 1.0;
    let camera = traffic.cars[0].render_pose(1.0).position;
    let on = TailTrailStyle { enhanced: true, ..Default::default() };
    // The cars stand on the grid: the history is a straight run that ends where they are drawn.
    let burn = |traffic: &mut TrafficWorld, burning: bool, style: TailTrailStyle| {
        for car in &mut traffic.cars {
            let pose = car.render_pose(1.0).transform();
            car.tail_trails.step(pose, burning, 60.0);
        }
        traffic.advance_tail_trails(1.0 / 60.0, style, camera);
    };
    burn(traffic, true, on);
    let racers = |traffic: &TrafficWorld| traffic.cars.iter().filter(|car| car.is_racer()).count();
    assert_eq!(racers(traffic), 6);
    for car in traffic.cars.iter().filter(|car| car.is_racer()) {
        assert!(car.nos_glow() > 0.0 && car.lamp_state().nos_glow > 0.0, "{}", car.name);
        assert!(!ribbons(car).textured.is_empty(), "{}: the glow on the lamps", car.name);
        let tails = car.rig.lights().lamps().iter().filter(|l| l.kind == crate::scenes::world::car_lights::Kind::Tail);
        for lamp in tails {
            let (origin, ..) = car.rig.lights().trail_source(lamp);
            assert!(origin.distance(lamp.at) < 0.25, "{}: {origin:?} for the lamp at {:?}", car.name, lamp.at);
        }
    }
    // Release: the lamps stop at once, the light in the air fades out.
    burn(traffic, false, on);
    assert!(traffic.cars.iter().all(|car| car.nos_glow() == 0.0));
    assert!(traffic.cars.iter().any(|car| !ribbons(car).textured.is_empty()));
    for _ in 0..12 {
        burn(traffic, false, on);
    }
    assert!(traffic.cars.iter().all(|car| ribbons(car).textured.is_empty()));
    // The player's switches hold for the opponents.
    for style in [TailTrailStyle { enabled: false, ..on }, TailTrailStyle { enhanced: false, ..on }] {
        burn(traffic, true, on);
        burn(traffic, true, style);
        assert!(traffic.cars.iter().all(|car| ribbons(car).textured.is_empty() && car.nos_glow() == 0.0));
    }
}

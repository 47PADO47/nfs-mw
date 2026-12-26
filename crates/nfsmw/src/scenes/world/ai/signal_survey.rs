//! A survey of the indicators on the installed roads: minutes of real traffic round junctions all over the map, recorded
//! car by car. `NFSMW_SIGNAL_SURVEY=<file>` writes the recording as CSV.

use std::fmt::Write as _;

use crate::app::test_backend::NullBackend;
use crate::input::ActionState;
use crate::scenes::world::ai::racer::installed_tests::{FRAME_FOR_LOADERS, loaded_world};
use crate::scenes::world::drive::STEP;
use crate::scenes::world::{View, WorldScene, space};
use crate::viewer::Scene;

#[path = "signal_survey/verdict.rs"]
mod verdict;
use verdict::{Verdict, percentile};

const PLACES: usize = 14;
const CARS: usize = 45;
const SECONDS_TO_FILL: f32 = 12.0;
/// The filling waits for the car models, which load beside it: this many steps between two waits.
const FILL_STEPS: usize = 4;
const SECONDS: f32 = 60.0;
/// Physics steps between two rows of the recording.
const EVERY: usize = 6;

/// Junctions far from each other, `palmont`'s or Rockport's.
fn places(scene: &WorldScene, palmont: bool) -> Vec<glam::Vec3> {
    let world = scene.traffic.as_ref().expect("traffic");
    let all: Vec<glam::Vec3> = world
        .junctions
        .controller
        .approaches()
        .iter()
        .map(|a| space::to_render(a.stop_position.to_array()))
        .filter(|at| (at.x < -5000.0) == palmont)
        .collect();
    let mut chosen = vec![all[0]];
    while chosen.len() < PLACES {
        let nearest = |p: &glam::Vec3| chosen.iter().map(|c| c.distance(*p)).fold(f32::INFINITY, f32::min);
        let far = *all.iter().max_by(|a, b| nearest(a).total_cmp(&nearest(b))).unwrap();
        chosen.push(far);
    }
    chosen
}

fn settle(scene: &mut WorldScene, renderer: &mut NullBackend) {
    let centres = scene.foci();
    scene.residency.update_centres(renderer, &centres);
    if !scene.residency.complete() {
        std::thread::sleep(FRAME_FOR_LOADERS);
    }
}

fn record(palmont: bool) -> String {
    let (mut scene, mut renderer) = loaded_world();
    scene.tuning.turn_signals = true;
    scene.traffic_setting.lights = true;
    scene.traffic_setting.cop_share = crate::settings::Percent(5);
    scene.traffic_manual = Some(CARS);
    let input = ActionState::default();
    let mut out = String::new();
    for (place, at) in places(&scene, palmont).into_iter().enumerate() {
        scene.view = View::Fly;
        scene.camera.position = at + glam::Vec3::Z * 12.0;
        for _ in 0..4000 {
            settle(&mut scene, &mut renderer);
            if scene.residency.complete() && scene.residency.counts().1 == 0 {
                break;
            }
        }
        for tick in 0..((SECONDS_TO_FILL + SECONDS) / STEP) as usize {
            // Look every way in turn, so that cars arrive from all sides.
            scene.camera.yaw = (tick / 600) as f32 * 1.7;
            settle(&mut scene, &mut renderer);
            if (tick as f32) * STEP < SECONDS_TO_FILL && tick % FILL_STEPS == 0 {
                std::thread::sleep(FRAME_FOR_LOADERS);
            }
            scene.update(&mut renderer, &input, STEP);
            if tick as f32 * STEP < SECONDS_TO_FILL || tick % EVERY != 0 {
                continue;
            }
            let time = tick as f32 * STEP;
            let world = scene.traffic.as_ref().unwrap();
            for car in &world.cars {
                if let Some(row) = car.signal_row(&world.network, &world.index) {
                    writeln!(out, "{place},{time:.2},{row}").unwrap();
                }
            }
        }
        eprintln!("place {place} at {at:.0}: {} cars", scene.traffic.as_ref().unwrap().cars.len());
    }
    let net = &scene.traffic.as_ref().unwrap().network;
    if let Some(file) = std::env::var_os("NFSMW_SIGNAL_SURVEY") {
        let name = |what: &str| format!("{}-{palmont}-{what}.csv", file.to_string_lossy());
        std::fs::write(name("cars"), &out).unwrap();
        let mut roads = String::new();
        for (i, seg) in net.segments.iter().enumerate() {
            let [a, b] = seg.nodes.map(|n| net.node(n).position);
            let ways = seg.nodes.map(|n| net.node(n).segments.len());
            writeln!(
                roads,
                "{i},{},{},{:.1},{:.1},{:.1},{:.1},{},{},{},{}",
                seg.nodes[0], seg.nodes[1], a.x, a.z, b.x, b.z, ways[0], ways[1], seg.flags, seg.length
            )
            .unwrap();
        }
        std::fs::write(name("roads"), roads).unwrap();
    }
    out
}

/// Nearly every signal comes to a turn or a change of lane, starts a few seconds before it and ends with it.
fn check(recording: &str) {
    let verdict = Verdict::of(recording);
    let at = |values: &[f32]| [0.1, 0.5, 0.9].map(|share| percentile(values, share));
    let (before, after) = (at(&verdict.before), at(&verdict.after));
    eprintln!(
        "{} signals in {:.0} s, {} for nothing in {:.0} s; before the turn {before:.1?} s, after it {after:.1?} s",
        verdict.signals, verdict.seconds, verdict.wrong, verdict.wrong_seconds
    );
    assert!(verdict.signals > 20, "too few to judge");
    assert!(verdict.wrong * 20 <= verdict.signals, "signals for nothing");
    assert!((2.0..4.0).contains(&before[1]) && after[1].abs() < 1.2, "out of time");
}

#[test]
#[ignore = "needs the installed game; minutes of traffic, CPU only"]
fn installed_signal_survey_rockport() {
    check(&record(false));
}

#[test]
#[ignore = "needs both installed games (NFSMW_GAME_DIR and NFSC_GAME_DIR); minutes of traffic, CPU only"]
fn installed_signal_survey_palmont() {
    check(&record(true));
}

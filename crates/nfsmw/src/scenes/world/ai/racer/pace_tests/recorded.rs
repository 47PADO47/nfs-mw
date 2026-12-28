//! Optional capture inputs for the installed pace test. A player trajectory plus a
//! verified active car lets us compare the other drivers with the intended equipment.
//! A short command sequence lets the human driver move freely instead of feeding poses.
use crate::scenes::world::{WorldScene, drive::DriveInput};
use crate::viewer::Scene;
use nfsmw_career::save::ProfileSave;

#[derive(serde::Deserialize)]
pub(super) struct Commands {
    // Seconds from GO, throttle, brake, horizontal stick, handbrake, nitrous.
    pub samples: Vec<(f32, f32, f32, f32, bool, bool)>,
    pub duration: f32,
    #[serde(default)]
    shifts: Vec<(f32, i8)>,
    #[serde(default)]
    breaker: Vec<f32>,
}

impl Commands {
    fn at(&self, time: f32) -> DriveInput {
        let idx = self.samples.partition_point(|s| s.0 <= time);
        let Some((_, throttle, brake, steer, handbrake, nos)) = idx.checked_sub(1).map(|i| self.samples[i]) else {
            return DriveInput::default();
        };
        DriveInput { throttle, brake, steer, handbrake, nos, ..Default::default() }
    }

    pub(super) fn stage(&self, scene: &mut WorldScene) {
        let race = scene.race.as_ref().and_then(|r| r.engine.as_ref());
        let Some(blackbox_race::Phase::Countdown { left }) = race.map(|r| r.phase()) else { return };
        let player = scene.players.lead_mut().unwrap();
        let commands = self.at(-left);
        if let Some(sim) = player.sim() {
            let [display, throttle, torque, _] = sim.player_power_sample();
            let car = sim.telemetry();
            eprintln!("STAGED {} {} {display} {throttle} {torque} {} {}", -left, car.rpm, car.gear, commands.throttle);
        }
        player.set_remote_input(Some(commands));
    }

    pub(super) fn drive(&self, scene: &mut WorldScene, renderer: &mut dyn blackbox_gfx::RenderBackend) {
        use crate::input::ActionState;
        use crate::scenes::world::drive::STEP;
        assert!(self.samples.windows(2).all(|s| s[0].0 < s[1].0));
        assert!(self.duration.is_finite() && self.duration > 0.0);
        let mut last_time = -1.0;
        for _ in 0..30_000 {
            let time = scene.race.as_ref().unwrap().engine.as_ref().unwrap().elapsed();
            let player = scene.players.lead_mut().unwrap();
            let state = player.ai_body();
            let sim = player.sim().expect("player physics active");
            let car = sim.telemetry();
            let [display, throttle, torque, assist] = sim.player_power_sample();
            let mut commands = self.at(time);
            let edge = |when| last_time < when && when <= time;
            commands.shift_up = self.shifts.iter().any(|&(when, dir)| edge(when) && dir > 0);
            commands.shift_down = self.shifts.iter().any(|&(when, dir)| edge(when) && dir < 0);
            commands.speedbreaker = self.breaker.iter().copied().any(edge);
            if (commands.shift_up || commands.shift_down || time == 0.0) && sim.drag_shifts().is_some() {
                eprintln!("SHIFT {time} at={} {}", car.gear, sim.drag_diagnostics());
            }
            if time > last_time {
                eprintln!(
                    "PLAYER {time} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {display} {throttle} {torque} {assist}",
                    state.position.x,
                    state.position.y,
                    state.position.z,
                    state.forward.x,
                    state.forward.y,
                    car.speed_mps,
                    car.rpm,
                    car.gear,
                    car.nos,
                    car.nos_burning,
                    car.wheels_on_ground,
                    commands.throttle,
                    commands.brake,
                    commands.steer,
                    car.red_line,
                    car.idle
                );
                last_time = time;
            }
            if time >= self.duration || scene.race.as_ref().unwrap().engine.as_ref().unwrap().racers()[0].done() {
                let player = scene.players.lead().unwrap();
                eprintln!(
                    "DRIVE_RESULT t={time} shifts={:?} blown={} race={:?}",
                    player.sim().unwrap().drag_shifts(),
                    player.sim().unwrap().drag_blown(),
                    scene.race.as_ref().unwrap().engine.as_ref().unwrap().racers()[0]
                );
                return;
            }
            player.set_remote_input(Some(commands));
            scene.update(renderer, &ActionState::default(), STEP);
        }
        panic!("no progress under player commands");
    }
}

#[derive(serde::Deserialize)]
pub(super) struct CapturedCar {
    file: std::path::PathBuf,
    // A selected car can change between the profile snapshot and the green light.
    handle: u32,
}

/// Decode the native save as read-only data. Do not select or persist the test profile.
pub(super) fn configure(scene: &mut WorldScene, capture: &CapturedCar, model: &str) {
    let save = ProfileSave::parse(&std::fs::read(&capture.file).unwrap()).unwrap();
    let settings = save.settings().unwrap();
    let cars = save.stable().unwrap();
    let handle = capture.handle;
    let car = cars.car_by_handle(handle).expect("active car");
    let record = cars.customization_for_handle(handle).expect("active hardware");
    eprintln!(
        "PACE_RECORD model={model} key={:#x} levels={:?} junkman={} tune={} adaptive={}",
        car.vehicle_key,
        record.performance(),
        record.junkman(),
        record.active_tuning(),
        settings.adaptive_bonus
    );
    scene.discover_garage_parts(model).unwrap();
    let catalog = &scene.garage;
    let entry = catalog.cars.iter().find(|c| c.folder == model).unwrap();
    assert_eq!(car.vehicle_key, blackbox_attrib::vlt_hash(&entry.physics_name.to_ascii_lowercase()));
    let selected =
        crate::scenes::world::career_preview_selection(&scene.dir, catalog, model, "Pace", handle, &record, None)
            .unwrap();
    let physics =
        scene.physics.car_with_customization(&entry.physics_name, selected.performance, &selected.parts).unwrap();
    let player = scene.players.lead_mut().unwrap();
    player.set_performance(physics, selected.performance);
    player.set_tuning(selected.tuning, selected.tuning.normalized().unwrap());
}

pub(super) fn lanes(scene: &WorldScene, samples: &[(f32, [f32; 3], [f32; 3], f32)]) {
    use blackbox_roads::{LaneType, right_of, travel_profile};
    let Some(route) = &scene.race.as_ref().unwrap().route else { return };
    let net = scene.traffic.as_ref().unwrap().road_graph().0;
    for &(time, position, _, speed) in samples {
        let p = glam::Vec3::from(position);
        let Some(hit) = route.locate(net, p, 0..route.legs.len()) else { continue };
        let step = route.steps[hit.step];
        let profile = travel_profile(net, step.segment, step.node_ind, true);
        let lanes: Vec<_> = profile
            .zones
            .iter()
            .enumerate()
            .filter(|(_, z)| z.in_mask(LaneType::Drag.selectable_mask()))
            .map(|(i, z)| (i, z.kind, profile.signed_offset(i)))
            .collect();
        let delta = (p - hit.position).dot(right_of(hit.forward));
        eprintln!("LANES {time} {speed} {} {delta} {} {} {lanes:?}", hit.distance, step.segment, hit.gap);
    }
}

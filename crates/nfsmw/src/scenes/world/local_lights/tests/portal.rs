//! Drive across the same installed tunnel portal in both directions using the normal player input.
use super::*;
use std::io::Write;

#[test]
#[ignore = "requires installed game and GPU; optional 4K RGBA frame stream"]
fn installed_vehicle_lighting_tunnel_drive() {
    let (dir, _mods) = capture_install();
    let mut frames = std::env::var_os("NFSMW_LAMP_RGBA").map(|path| std::fs::File::create(path).unwrap());
    let size = if frames.is_some() { (3840, 2160) } else { (640, 360) };
    let mut renderer = Renderer::headless(
        size,
        RendererOptions {
            backend: blackbox_gfx::GraphicsApi::Vulkan,
            vsync: false,
            force_fallback_adapter: false,
            pipeline_cache_dir: None,
        },
    )
    .unwrap();
    let settings = crate::settings::Settings::load(Default::default());
    renderer.apply_graphics(&settings.graphics());
    let lamps = RenderExperiments {
        full_day_night: true,
        auto_player_lights: true,
        local_headlights: true,
        local_tail_lights: true,
        ..settings.appearance.lighting
    };
    let mut world = WorldScene::open(
        &dir,
        Options {
            at: Some([455.0, 1928.0]),
            height: 3.0,
            heading: 180.0,
            pitch: -8.0,
            fog_distance: 2000.0,
            wait_for_load: true,
            drive: Some(DriveOptions { car: "911TURBO".into(), script: None }),
        },
    )
    .unwrap();
    world.set_world_tuning((&settings).into());
    world.set_car_shading(settings.effective_car_shading());
    world.set_rain(false, 0.0);
    world.init(&mut renderer).unwrap();
    renderer.set_render_experiments(lamps);
    wait_ready(&mut world, &mut renderer);
    world.traffic = None;
    world.set_environment(crate::viewer::Environment { hour: 12.0, ..Default::default() });
    let pressed = |key| {
        let mut keys = crate::input::Snapshot::default();
        keys.keys.insert(key);
        let mut state = ActionState::default();
        state.update(&crate::input::Bindings::default(), &keys, false);
        state
    };
    let throttle = pressed(bevy_input::keyboard::KeyCode::KeyW);
    let brake = pressed(bevy_input::keyboard::KeyCode::Space);
    for (entering, near, heading) in [(true, [455.0, 1928.0], std::f32::consts::PI), (false, [378.0, 1931.0], 0.0)] {
        world.players.lead_mut().unwrap().respawn_near(near, Some(heading));
        world.update(&mut renderer, &ActionState::default(), 0.0);
        wait_ready(&mut world, &mut renderer);
        // Allow the previous placement's exit hold to settle before the take.
        for _ in 0..175 {
            world.update(&mut renderer, &brake, 0.05);
        }
        let inside = |w: &WorldScene| {
            let at = w.players.lead().unwrap().position();
            super::super::super::lamp_sensor::enclosed(
                w.audio_environment.as_ref(),
                Vec3::from_array(space::to_physics(at)),
            )
        };
        assert_ne!(
            inside(&world),
            entering,
            "start on the correct side at {:?}",
            world.players.lead().unwrap().position()
        );
        let initial = world.players.lead().unwrap().lamp_source().3;
        assert_eq!(
            initial.beam_level(),
            f32::from(!entering),
            "start at {:?}, rain {}, night {:?}, sensor {:?}",
            world.players.lead().unwrap().position(),
            world.rain.intensity(),
            world.sun.cycle().map(|c| c.night),
            world.players.lead().unwrap().lamp_sensor
        );
        let mut crossed = None;
        let mut faded = false;
        let mut hold_frames = 0;
        for frame in 0..360 {
            let input = if crossed.is_some() { &brake } else { &throttle };
            for _ in 0..3 {
                world.update(&mut renderer, input, 1.0 / 60.0);
            }
            let drive = world.players.lead().unwrap();
            let level = drive.lamp_source().3.beam_level();
            if inside(&world) == entering && crossed.is_none() {
                eprintln!("portal entering={entering} frame={frame} at {:?}, beam={level}", drive.position());
                crossed = Some(frame);
            }
            if let Some(first) = crossed {
                if level > 0.0 && level < 1.0 {
                    faded = true;
                }
                if !entering && level == 1.0 {
                    hold_frames += 1;
                }
                if frame - first >= (if entering { 27 } else { 132 }) {
                    assert_eq!(level, f32::from(entering));
                    break;
                }
            }
            if let Some(file) = frames.as_mut() {
                world.prepare_frame(&mut renderer, size.0 as f32 / size.1 as f32);
                let (params, instances) = world.frame(size.0 as f32 / size.1 as f32);
                renderer.render(&params, instances).unwrap();
                file.write_all(&renderer.read_output().unwrap().unwrap().rgba).unwrap();
            }
        }
        assert!(
            crossed.is_some() && faded,
            "cross the portal and observe a partial beam; car at {:?}",
            world.players.lead().unwrap().position()
        );
        if !entering {
            assert!((96..=109).contains(&hold_frames), "exit held {hold_frames} frames at 20 Hz");
        }
    }
    world.close(&mut renderer);
}

pub(super) fn capture_install() -> (GameDir, Option<crate::modding::Mods>) {
    use clap::Parser;
    let game = std::path::PathBuf::from(std::env::var_os("NFSMW_GAME_DIR").expect("install"));
    match std::env::var_os("NFSMW_LAMP_MODS") {
        Some(folder) => {
            let cmd = crate::cli::Cli::parse_from([
                std::ffi::OsString::from("nfsmw"),
                "view-world".into(),
                "--mods-dir".into(),
                folder,
            ])
            .command
            .unwrap();
            let (dir, mods) = crate::modding::open_install(Some(&game), cmd.view_args().unwrap()).unwrap();
            (dir, Some(mods))
        }
        None => (GameDir::open(game).unwrap(), None),
    }
}

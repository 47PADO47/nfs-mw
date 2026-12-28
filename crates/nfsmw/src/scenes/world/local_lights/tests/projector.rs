//! Matched night drives through the same street using the player input and traffic actor paths.
use super::*;
use std::io::Write;

#[test]
#[ignore = "requires installed game and GPU; optionally records consecutive dry and wet 4K takes"]
fn installed_projector_and_log_trailer_drive() {
    let (dir, _mods) = portal::capture_install();
    let mut output = std::env::var_os("NFSMW_LENS_RGBA").map(|p| std::fs::File::create(p).unwrap());
    let size = if output.is_some() { (3840, 2160) } else { (640, 360) };
    let settings = crate::settings::Settings::load(Default::default());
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
    renderer.apply_graphics(&settings.graphics());
    let mut keys = crate::input::Snapshot::default();
    keys.keys.insert(bevy_input::keyboard::KeyCode::KeyW);
    let mut throttle = ActionState::default();
    throttle.update(&crate::input::Bindings::default(), &keys, false);
    for wet in [false, true] {
        let mut world = WorldScene::open(
            &dir,
            Options {
                at: Some([2095., 851.]),
                height: 3.,
                heading: 150.,
                pitch: -8.,
                fog_distance: 2000.,
                wait_for_load: true,
                drive: Some(DriveOptions { car: "911TURBO".into(), script: None }),
            },
        )
        .unwrap();
        world.set_car_shading(settings.effective_car_shading());
        world.set_world_tuning((&settings).into());
        world.init(&mut renderer).unwrap();
        renderer.set_render_experiments(RenderExperiments {
            full_day_night: true,
            auto_player_lights: true,
            local_headlights: true,
            ..settings.appearance.lighting
        });
        wait_ready(&mut world, &mut renderer);
        world.set_rain(wet, f32::from(wet));
        world.set_environment(crate::viewer::Environment {
            hour: 22.,
            cloud_override: Some(f32::from(wet)),
            road_wetness_override: Some(f32::from(wet)),
            ..Default::default()
        });
        world.command(&mut renderer, "traffic", &["off"]).unwrap().unwrap();
        world.command(&mut renderer, "traffic", &["spawn", "semilog", "28"]).unwrap().unwrap();
        world.command(&mut renderer, "traffic", &["warmup", "0.4"]).unwrap().unwrap();
        wait_ready(&mut world, &mut renderer);
        let start = world.players.lead().unwrap().position();
        for _ in 0..100 {
            for _ in 0..3 {
                world.update(&mut renderer, &throttle, 1. / 60.);
            }
            world.prepare_frame(&mut renderer, 16. / 9.);
            let (params, instances) = world.frame(16. / 9.);
            renderer.render(&params, instances).unwrap();
            if let Some(file) = output.as_mut() {
                file.write_all(&renderer.read_output().unwrap().unwrap().rgba).unwrap();
            }
        }
        let drive = world.players.lead().unwrap();
        assert!(drive.position().distance(start) > 5.);
        assert_eq!(drive.lamp_source().3.optics.projector, Some(true));
        eprintln!("wet={wet}: drove {:.1} metres", drive.position().distance(start));
        world.close(&mut renderer);
    }
}

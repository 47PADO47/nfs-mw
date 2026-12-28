//! An emission count can pass even when every shaving is hidden inside the car.
use super::*;
use crate::{
    input::ActionState,
    scenes::world::{DriveOptions, Options, WorldScene},
    viewer::Scene,
};
use blackbox_render::{Renderer, RendererOptions};
use std::time::{Duration, Instant};

#[test]
#[ignore = "needs installed vehicle and road data and Vulkan"]
fn installed_enhanced_guardrail_scrape_lights_visible_pixels() {
    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let mut renderer = Renderer::headless(
        (3840, 2160),
        RendererOptions {
            backend: blackbox_gfx::GraphicsApi::Vulkan,
            vsync: false,
            force_fallback_adapter: false,
            pipeline_cache_dir: None,
        },
    )
    .unwrap();
    let mut world = WorldScene::open(
        &dir,
        Options {
            at: Some([1979.0, 1617.0]),
            height: 40.0,
            heading: 45.0,
            pitch: -12.0,
            fog_distance: 1500.0,
            wait_for_load: true,
            drive: Some(DriveOptions {
                car: "BMWM3GTR".into(),
                script: Some("2.5:throttle=1;1.2:throttle=1,steer=-0.10;4.5:throttle=1,steer=-0.033333".into()),
            }),
        },
    )
    .unwrap();
    world.init(&mut renderer).unwrap();
    world.set_vehicle_effects(true, false);
    world.set_spark_style(crate::settings::SparkStyle::Enhanced);
    let input = ActionState::default();
    let start = Instant::now();
    while !world.ready_for_benchmark() {
        world.update(&mut renderer, &input, 1.0 / 60.0);
        std::thread::sleep(Duration::from_millis(3));
        assert!(start.elapsed() < Duration::from_secs(90));
    }
    let folder = std::env::var_os("NFSMW_WALL_CAPTURE_DIR").map(std::path::PathBuf::from);
    let mut brightest = 0;
    let mut frames = 0;
    let mut reflected = 0;
    for tick in 0..440 {
        world.update(&mut renderer, &input, 1.0 / 60.0);
        if world.impact_fx.wall.emitted == 0 {
            continue;
        }
        if frames >= 60 {
            break;
        }
        let compare = frames % 4 == 0 && world.impact_fx.wall.particles.iter().any(|p| p.kind == KindFx::Hot);
        frames += 1;
        if !compare && folder.is_none() {
            continue;
        }
        world.prepare_frame(&mut renderer, 16.0 / 9.0);
        let mut draw = |world: &mut WorldScene| {
            world.upload_effects(&mut renderer);
            blackbox_gfx::RenderBackend::set_focus_filter(&mut renderer, Default::default());
            let (mut frame, instances) = world.frame(16.0 / 9.0);
            frame.camera_cut = true;
            renderer.render(&frame, instances).unwrap();
            renderer.read_output().unwrap().unwrap()
        };
        let lit = draw(&mut world);
        if let Some(dir) = &folder {
            let file = std::fs::File::create(dir.join(format!("frame-{frames:03}.png"))).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), lit.width, lit.height);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.set_compression(png::Compression::Fast);
            enc.write_header().unwrap().write_image_data(&lit.rgba).unwrap();
        }
        if !compare {
            continue;
        }
        let particles = std::mem::take(&mut world.impact_fx.wall.particles);
        let lights = std::mem::take(&mut world.impact_fx.wall.lights);
        let plain = draw(&mut world);
        let spill = !lights.is_empty();
        world.impact_fx.wall.lights = lights;
        if spill && reflected < 100 {
            let illumination = draw(&mut world);
            reflected = reflected.max(
                illumination
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(plain.rgba.as_chunks::<4>().0)
                    .filter(|(on, off)| i16::from(on[0]) - i16::from(off[0]) > 5)
                    .count(),
            );
        }
        world.impact_fx.wall.particles = particles;
        let pixels = lit
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(plain.rgba.as_chunks::<4>().0)
            .filter(|(on, off)| {
                let red = i16::from(on[0]) - i16::from(off[0]);
                let blue = i16::from(on[2]) - i16::from(off[2]);
                red > 40 && red - blue > 26
            })
            .count();
        eprintln!("tick {tick}: {pixels} warm pixels, {}", world.impact_fx.wall.status());
        brightest = brightest.max(pixels);
    }
    eprintln!("local illumination without particles: {reflected} pixels");
    world.close(&mut renderer);
    assert!(frames > 0, "script missed the wall");
    assert!(brightest > 80, "at most {brightest} warm pixels at 4K");
}

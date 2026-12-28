//! Pan past a lit fixture with a fixed exposure to check motion and screen-edge falloff.
use super::super::*;
use crate::viewer::Scene;
use blackbox_gfx::{RenderBackend, RenderExperiments};
use blackbox_render::{Renderer, RendererOptions};

#[test]
#[ignore = "requires installed scenery and native GPU"]
fn installed_pan_past_stadium_lamp() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let size = (3840, 2160);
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
    let mut world = WorldScene::open(
        &dir,
        Options {
            at: Some([-280.0, 3103.0]),
            height: 8.0,
            heading: 225.0,
            pitch: 0.0,
            fog_distance: 2000.0,
            wait_for_load: true,
            drive: None,
        },
    )
    .unwrap();
    world.init(&mut renderer).unwrap();
    let start = std::time::Instant::now();
    while !world.ready() && start.elapsed() < std::time::Duration::from_secs(300) {
        world.update(&mut renderer, &ActionState::default(), 0.0);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(world.ready());
    world.set_environment(crate::viewer::Environment { hour: 22.0, ..Default::default() });

    renderer.set_render_experiments(RenderExperiments {
        original_world_materials: true,
        full_day_night: true,
        local_street_lights: true,
        local_street_glow: 1.0,
        local_street_strength: 1.6,
        local_street_range: 35.0,
        local_light_distance: 400.0,
        local_light_limit: 128,
        street_optics: true,
        local_shadow_count: 0,
        local_light_fog: 0.5,
        ..Default::default()
    });
    let out = std::env::var_os("NFSMW_OPTICS_REVIEW").map(std::path::PathBuf::from);
    if let Some(path) = &out {
        std::fs::create_dir_all(path).unwrap();
    }
    super::super::camera_pose::command(&mut world, &["-276", "3109", "189.7", "224.7", "3.5", "29"]).unwrap();
    let centre = world.camera.yaw;
    let mut peaks = Vec::new();
    for index in 0..72 {
        world.camera.yaw = centre + (index as f32 / 71.0 - 0.5) * 52.0_f32.to_radians();
        world.update(&mut renderer, &ActionState::default(), 0.0);
        let (frame, instances) = world.frame(size.0 as f32 / size.1 as f32);
        renderer.render(&frame, instances).unwrap();
        let image = renderer.read_output().unwrap().unwrap();
        assert_eq!(image.rgba.len(), 3840 * 2160 * 4);
        let mut sum = 0u64;
        let mut count = 0u64;
        for (y, row) in image.rgba.as_chunks::<15360>().0.iter().enumerate().take(1050).skip(650) {
            for (x, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
                if pixel[0] > 210 && pixel[1] > 145 && y > 680 {
                    sum += x as u64;
                    count += 1;
                }
            }
        }
        if let Some(centre) = sum.checked_div(count) {
            peaks.push(centre);
        }
        if let Some(path) = &out {
            let file = std::fs::File::create(path.join(format!("frame-{index:03}.png"))).unwrap();
            let mut encoder = png::Encoder::new(file, size.0, size.1);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.write_header().unwrap().write_image_data(&image.rgba).unwrap();
        }
    }
    assert!(peaks.len() > 45, "the lit lens must remain visible through the pan: {peaks:?}");
    assert!(peaks.iter().any(|&p| p < 1000) && peaks.iter().any(|&p| p > 2840), "lamp must cross the view: {peaks:?}");
}

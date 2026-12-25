//! A menu room looks the same whatever hour and weather the world behind it has (`viewer/indoors.rs`).
use super::super::{Options, WorldScene};
use crate::frontend::{Look, MenuScene};
use crate::garage::{Selection, View};
use crate::input::ActionState;
use crate::settings::{Partial, Settings};
use crate::viewer::{Environment, Scene};
use blackbox_gfx::{RenderBackend, RgbaImage};
use blackbox_render::{Renderer, RendererOptions};
use game_install::GameDir;

const SIZE: (u32, u32) = (1920, 1080);
const ASPECT: f32 = 16.0 / 9.0;
const CAR: &str = "COBALTSS";

fn run(scene: &mut dyn Scene, renderer: &mut Renderer, frames: usize) {
    for _ in 0..frames {
        scene.update(renderer, &ActionState::default(), 1.0 / 30.0);
        scene.prepare_frame(renderer, ASPECT);
        let (frame, instances) = scene.frame(ASPECT);
        renderer.render(&frame, instances).unwrap();
    }
}

fn wait(scene: &mut dyn Scene, renderer: &mut Renderer) {
    let start = std::time::Instant::now();
    while !scene.ready() {
        assert!(start.elapsed().as_secs() < 300, "the scene must load");
        scene.update(renderer, &ActionState::default(), 0.0);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// The camera at rest and the exposure settled.
fn picture(scene: &mut dyn Scene, renderer: &mut Renderer, name: String) -> (String, RgbaImage) {
    let start = std::time::Instant::now();
    while start.elapsed().as_secs_f32() < 5.0 {
        run(scene, renderer, 10);
    }
    let image = renderer.read_output().unwrap().unwrap();
    if let Some(folder) = std::env::var_os("NFSMW_ROOM_OUT") {
        let path = std::path::PathBuf::from(folder).join(format!("{name}.png"));
        let mut encoder = png::Encoder::new(std::fs::File::create(path).unwrap(), SIZE.0, SIZE.1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(&image.rgba).unwrap();
    }
    (name, image)
}

/// Every room as the player reaches it out of a world at `hour` in pouring `rain`: the shop over the living world, and the menus
/// that replace it.
fn rooms(dir: &GameDir, settings: &Settings, hour: f32, rain: f32) -> Vec<(String, RgbaImage)> {
    let options =
        RendererOptions { backend: blackbox_gfx::GraphicsApi::Vulkan, vsync: false, ..RendererOptions::default() };
    let mut renderer = Renderer::headless(SIZE, options).expect("a Vulkan GPU");
    crate::app::graphics::Applied::default().apply(&mut renderer, settings, true);
    renderer.set_render_experiments(settings.appearance.lighting);
    let at = Some([1598.0, 2212.0]);
    let options =
        Options { at, height: 8.0, heading: 0.0, pitch: 0.0, fog_distance: 2000.0, wait_for_load: true, drive: None };
    let mut world = WorldScene::open(dir, options).unwrap();
    world.set_car_shading(settings.car_shading);
    world.set_rain(rain > 0.0, rain);
    world.init(&mut renderer).unwrap();
    wait(&mut world, &mut renderer);
    let wetness = Some(rain);
    world.set_environment(Environment {
        hour,
        settle_clouds: true,
        road_wetness_override: wetness,
        ..Default::default()
    });
    run(&mut world, &mut renderer, 20);
    let mut out = vec![picture(&mut world, &mut renderer, format!("world-{hour}"))];

    world.garage.draft = Selection { car: CAR.into(), ..Default::default() };
    for (name, view, camera) in [
        ("customisation", View::Customization, "customize_customizemain"),
        ("backroom", View::Backroom, "customize_customizemain"),
    ] {
        world.garage_view(&mut renderer, view, camera).unwrap();
        out.push(picture(&mut world, &mut renderer, format!("{name}-{hour}")));
    }
    world.cancel_garage(&mut renderer).unwrap();
    run(&mut world, &mut renderer, 5);

    let mut world = Some(world);
    for name in ["carlot", "safehouse", "main"] {
        // As `Host::replace_scene`: the new scene first, then the old one goes.
        renderer.set_colour_treatment(None, None);
        renderer.set_reflection_scene(None);
        crate::viewer::indoors::enter(&mut renderer);
        let mut menu = MenuScene::with_look(Some(dir.clone()), Look::from_cli(name, Some(CAR)).unwrap());
        menu.set_car_shading(settings.car_shading);
        menu.init(&mut renderer).unwrap();
        if let Some(mut world) = world.take() {
            world.close(&mut renderer);
        }
        wait(&mut menu, &mut renderer);
        out.push(picture(&mut menu, &mut renderer, format!("{name}-{hour}")));
        menu.close(&mut renderer);
    }
    out
}

/// The settings come from the profile in `BLACKBOX_PROFILE_DIR`, ray tracing from `NFSMW_RAY_TRACING`; `NFSMW_ROOM_OUT` keeps
/// the pictures.
#[test]
#[ignore = "requires the installed game and a Vulkan GPU"]
fn installed_rooms_look_the_same_at_noon_and_on_a_rainy_night() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("select an install")).unwrap();
    let mut settings = Settings::load(Partial::default());
    settings.appearance.lighting.full_day_night = true;
    blackbox_render::want_rays(settings.ray_tracing != crate::settings::RayTracingLevel::Off);
    let noon = rooms(&dir, &settings, 12.0, 0.0);
    let night = rooms(&dir, &settings, 0.0, 1.0);
    let mut worst = Vec::new();
    for ((name, noon), (_, night)) in noon.iter().zip(&night) {
        let sum: u64 = noon.rgba.iter().zip(&night.rgba).map(|(a, b)| u64::from(a.abs_diff(*b))).sum();
        let mean = sum as f64 / noon.rgba.len() as f64;
        let light =
            |image: &RgbaImage| image.rgba.iter().map(|&v| u64::from(v)).sum::<u64>() as f64 / image.rgba.len() as f64;
        eprintln!("{name}: differs {mean:.3} of 255, brightness {:.2} and {:.2}", light(noon), light(night));
        worst.push((name.clone(), mean));
    }
    assert!(worst[0].1 > 5.0, "the world itself changes with the hour: {worst:?}");
    for (name, mean) in &worst[1..] {
        assert!(*mean < 1.0, "{name} shows the hour outside: {worst:?}");
    }
}

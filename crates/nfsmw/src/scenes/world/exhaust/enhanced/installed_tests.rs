//! Matched real-car captures, plus actual driving engagement and release.
use crate::garage::Selection;
use crate::scenes::world::*;
use crate::viewer::Scene;
use bevy_input::keyboard::KeyCode;
use blackbox_gfx::{EffectLayer, FrameParams, Instance, RgbaImage};
use blackbox_render::{Renderer, RendererOptions};
use clap::Parser;
use glam::camera::rh::view::look_at_mat4;
use glam::{Mat4, Vec3};
use std::time::{Duration, Instant};

fn save(name: &str, image: &RgbaImage) {
    let Some(dir) = std::env::var_os("NFSMW_EFFECTS_CAPTURE_DIR") else { return };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = std::fs::File::create(dir.join(format!("{name}.png"))).unwrap();
    let mut encoder = png::Encoder::new(file, image.width, image.height);
    encoder.set_compression(png::Compression::Fast);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&image.rgba).unwrap();
}

fn capture(renderer: &mut Renderer, frame: &FrameParams, instances: &[Instance], layer: &EffectLayer) -> RgbaImage {
    local_lights::Scratch::default().submit(renderer, &layer.flames, None);
    renderer.set_effects(layer);
    renderer.render(frame, instances).unwrap();
    renderer.read_output().unwrap().unwrap()
}

/// `NFSMW_EXHAUST_LOOK` captures the street-race flame in one of its named colours instead of the default jet.
/// `NFSMW_EXHAUST_STYLE` sets its sliders, in the form of the `[street_flame]` table.
fn look() -> crate::garage::ExhaustSelection {
    use crate::settings::StreetFlame;
    let Ok(name) = std::env::var("NFSMW_EXHAUST_LOOK") else { return Default::default() };
    let mut look = crate::garage::ExhaustSelection::street();
    if let Ok(style) = std::env::var("NFSMW_EXHAUST_STYLE") {
        look.street = toml::from_str(&style).unwrap();
    }
    if let Some((_, colours)) = StreetFlame::COLOURS.iter().find(|(known, _)| known.eq_ignore_ascii_case(&name)) {
        look.street.set_colours(*colours);
    }
    look
}

fn number(name: &str, default: f32) -> f32 {
    std::env::var(name).ok().map_or(default, |value| value.parse().unwrap())
}

/// `NFSMW_EXHAUST_PACK=n`: what the flames of 1, 2, 4 … n more cars ahead cost, from picture to picture in turns so that
/// other work on the machine hits all of them alike.
fn measure_pack(renderer: &mut Renderer, frame: &FrameParams, instances: &[Instance], own: &EffectLayer, car: Mat4) {
    let most = number("NFSMW_EXHAUST_PACK", 0.0) as usize;
    let mut packs = vec![EffectLayer::default()];
    for count in std::iter::successors(Some(1), |n| Some(n * 2)).take_while(|n| *n <= most) {
        let mut layer = EffectLayer::default();
        for place in 0..count {
            let aside = [0.0, -2.6, 2.6, -5.0][place % 4];
            let offset = car.transform_vector3(Vec3::new(5.5 * place as f32, aside, 0.0));
            layer.flames.extend(own.flames.iter().cloned().map(|mut flame| {
                flame.to_world = Mat4::from_translation(offset) * flame.to_world;
                if let Some(ball) = &mut flame.appearance.fireball {
                    ball.nozzle += offset;
                }
                flame
            }));
        }
        save(&format!("pack-{count}"), &capture(renderer, frame, instances, &layer));
        packs.push(layer);
    }
    let mut times = vec![Vec::new(); packs.len()];
    for _ in 0..60 {
        for (pack, times) in packs.iter().zip(&mut times) {
            let started = Instant::now();
            capture(renderer, frame, instances, pack);
            times.push(started.elapsed().as_secs_f32() * 1000.0);
        }
    }
    for (index, times) in times.iter_mut().enumerate() {
        times.sort_by(f32::total_cmp);
        eprintln!(
            "pack: {} cars, {} volumes, median {:.2} ms, 90% {:.2} ms",
            [0, 1, 2, 4, 8, 16][index],
            packs[index].flames.len(),
            times[30],
            times[54]
        );
    }
}

#[test]
#[ignore = "requires an installed game and a native GPU"]
fn installed_enhanced_exhaust_drives_and_captures_original_and_reference_flames() {
    let game = std::path::PathBuf::from(std::env::var_os("NFSMW_GAME_DIR").unwrap());
    let (dir, mods, settings) = match std::env::var_os("NFSMW_EFFECTS_MODS_DIR") {
        Some(root) => {
            let cli = crate::cli::Cli::parse_from([
                std::ffi::OsString::from("nfsmw"),
                "view-world".into(),
                "--mods-dir".into(),
                root,
            ]);
            let Some(crate::cli::Command::ViewWorld { view, .. }) = cli.command else { unreachable!() };
            let settings = crate::settings::Settings::load(view.settings_layer());
            let (dir, mods) = crate::modding::open_install(Some(&game), &view).unwrap();
            (dir, Some(mods), Some(settings))
        }
        None => (GameDir::open(&game).unwrap(), None, None),
    };
    let size = match (std::env::var_os("NFSMW_EXHAUST_4K").is_some(), settings.is_some()) {
        (true, _) => (3840, 2160),
        (_, true) => (1920, 1080),
        (_, false) => (1280, 720),
    };
    let aspect = size.0 as f32 / size.1 as f32;
    let api = match std::env::var("WGPU_BACKEND").as_deref() {
        Ok("dx12") => blackbox_gfx::GraphicsApi::Dx12,
        _ => blackbox_gfx::GraphicsApi::Vulkan,
    };
    let mut renderer = Renderer::headless(
        size,
        RendererOptions { backend: api, vsync: false, force_fallback_adapter: false, pipeline_cache_dir: None },
    )
    .unwrap();
    let ray_queries = blackbox_gfx::RenderBackend::ray_reflections_enabled(&renderer);
    if std::env::var("BLACKBOX_RT_REFLECTIONS").as_deref() == Ok("1") && api == blackbox_gfx::GraphicsApi::Vulkan {
        assert!(ray_queries, "RT-enabled Vulkan demo must expose the real hardware RT capability to F8");
    }
    let graphics = settings.as_ref().map(|settings| {
        blackbox_gfx::RenderBackend::set_display_settings(&mut renderer, settings.appearance.display.request());
        let resolved = blackbox_gfx::RenderBackend::apply_graphics(&mut renderer, &settings.graphics());
        blackbox_gfx::RenderBackend::set_render_experiments(&mut renderer, settings.appearance.lighting);
        resolved
    });
    let mut scene = WorldScene::open(
        &dir,
        Options {
            at: Some([2974.2, 3001.9]),
            height: 40.0,
            heading: 45.0,
            pitch: -20.0,
            fog_distance: 1500.0,
            wait_for_load: false,
            drive: None,
        },
    )
    .unwrap();
    if let Some(settings) = &settings {
        scene.set_car_shading(settings.car_shading);
        scene.set_detail(settings.detail);
        scene.set_road_reflections(settings.road_reflections, settings.road_reflection_resolution);
        scene.set_world_tuning(crate::settings::WorldTuning::from(settings));
        scene.set_rain(settings.always_rain, settings.rain_amount.amplitude());
    }
    scene.init(&mut renderer).unwrap();
    let folder = std::env::var("NFSMW_EXHAUST_CAR").unwrap_or_else(|_| "BMWM3GTR".into());
    let package = scene.garage.cars.iter().find(|c| c.folder == folder).unwrap().performance.maximum();
    let mut selection = Selection { car: folder, performance: package, ..Default::default() };
    if let Ok(kit) = std::env::var("NFSMW_EXHAUST_KIT") {
        use nfsmw_data::car::customization::{Catalog, Category};
        let catalog = Catalog::load(&dir, &selection.car).unwrap();
        let body = Category::Body as usize;
        let mut kits: Vec<_> = catalog.choices[body].iter().filter(|c| Some(c.hash) != catalog.stock[body]).collect();
        kits.sort_by_key(|c| &c.label);
        let choice = kits[kit.parse::<usize>().unwrap()];
        eprintln!("{} body kit {}", selection.car, choice.label);
        selection.parts.parts[body] = Some(choice.hash);
    }
    scene.apply_garage_selection(&mut renderer, selection).unwrap();
    scene.set_exhaust_flames(true);
    scene.tuning.enhanced_exhaust = true;
    if std::env::var_os("NFSMW_EXHAUST_DEFAULTS").is_some() {
        scene.tuning.exhaust_style = Default::default();
    }
    if settings.is_none() {
        scene.tuning.motion_blur.enabled = false;
    }
    if let Some(dir) = std::env::var_os("NFSMW_EFFECTS_CAPTURE_DIR") {
        let path = std::path::PathBuf::from(dir).join("garage-presets.toml");
        let payload = crate::garage::presets::encode(&scene.garage.applied).unwrap();
        crate::preset_store::save(&path, "NOS Demo", &payload).unwrap();
        let metadata = serde_json::json!({
            "size": [size.0, size.1],
            "mods": mods.as_ref().map(|m| m.loaded().into_iter().map(|m| m.id).collect::<Vec<_>>()),
            "graphics": format!("{graphics:?}"),
            "fixed_camera_flame_speed_mps": 60.0,
            "hardware_rt_available": ray_queries,
        });
        std::fs::write(path.with_file_name("capture-setup.json"), serde_json::to_string_pretty(&metadata).unwrap())
            .unwrap();
    }
    if let Some(hour) = std::env::var("NFSMW_EXHAUST_HOUR").ok().and_then(|hour| hour.parse().ok()) {
        let sun_mode = crate::viewer::Environment::default().sun_mode;
        scene.day.configure(crate::viewer::Environment { hour, sun_mode, ..scene.day.environment() });
    }
    let idle = ActionState::default();
    let started = Instant::now();
    while !scene.ready() {
        scene.update(&mut renderer, &idle, 1.0 / 60.0);
        assert!(started.elapsed() < Duration::from_secs(90), "installed scene did not become ready");
        std::thread::sleep(Duration::from_millis(5));
    }
    for _ in 0..30 {
        scene.update(&mut renderer, &idle, 1.0 / 60.0);
    }
    let drive = scene.players.lead_mut().unwrap();
    let spawn = road::Spawn { position: drive.physics_pose().position, heading: drive.heading() };
    let ground = drive::WorldGround { collision: scene.residency.collision(), surfaces: &scene.physics.surfaces };
    assert!(drive.sim_mut().unwrap().place_moving(&ground, spawn, 30.0));
    let mut burning = ActionState::default();
    burning.update_for_test(&crate::input::Bindings::default(), &[KeyCode::ArrowUp, KeyCode::ShiftLeft], &[], false);
    for _ in 0..15 {
        scene.update(&mut renderer, &burning, 1.0 / 60.0);
    }
    assert!(scene.players.lead_mut().unwrap().sim_mut().unwrap().telemetry().nos_burning);

    let before = scene.players.lead().unwrap().physics_pose().position;
    let mut customized = scene.garage.applied.clone();
    customized.exhaust = crate::garage::ExhaustSelection::aggressive();
    customized.exhaust.root = [60, 255, 100];
    customized.exhaust.tail = [170, 50, 255];
    scene.apply_garage_selection(&mut renderer, customized.clone()).unwrap();
    assert_eq!(
        scene.players.lead().unwrap().physics_pose().position,
        before,
        "appearance edits must not respawn the car"
    );
    scene.upload_effects(&mut renderer);
    let (custom_frame, custom_instances) = scene.frame(aspect);
    renderer.render(&custom_frame, custom_instances).unwrap();
    save("custom-colours", &renderer.read_output().unwrap().unwrap());
    customized.exhaust = look();
    scene.tuning.exhaust_style = customized.exhaust.style();
    scene.apply_garage_selection(&mut renderer, customized).unwrap();
    scene.upload_effects(&mut renderer);

    if std::env::var_os("NFSMW_EXHAUST_WET").is_some() {
        scene.wet_road.override_amount = Some(1.0);
        scene.prepare_frame(&mut renderer, aspect);
    }
    let (base, instances) = scene.frame(aspect);
    let instances = instances.to_vec();
    let pose = scene.players.lead().unwrap().pose();
    for (name, offset) in [("rear", Vec3::new(-4.0, -1.6, 1.1)), ("side", Vec3::new(-2.0, -2.8, 0.7))] {
        let eye = pose.transform().transform_point3(offset);
        let target = pose.transform().transform_point3(Vec3::new(-1.6, 0.0, 0.4));
        let frame = FrameParams { view: look_at_mat4(eye, target, Vec3::Z), camera_position: eye, ..base };
        let plain = capture(&mut renderer, &frame, &instances, &EffectLayer::default());
        save(&format!("{name}-plain"), &plain);
        for enhanced in [false, true] {
            let drive = scene.players.lead_mut().unwrap();
            drive.flames.set_enhanced(enhanced);
            let mut layer = EffectLayer::default();
            drive.flames.geometry_in_world(eye, (target - eye).normalize(), scene.residency.collision(), &mut layer);
            assert!(match enhanced {
                true => !layer.flames.is_empty(),
                false => !layer.textured.is_empty(),
            });
            if enhanced {
                let jets = layer.flames.iter().filter(|v| v.appearance.billow.is_none()).count();
                eprintln!("{name} active jets: {jets}");
            }
            let image = capture(&mut renderer, &frame, &instances, &layer);
            let changed = image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(plain.rgba.as_chunks::<4>().0.iter())
                .filter(|(a, b)| a != b)
                .count();
            assert!(changed > 8, "{name}, enhanced={enhanced}: {changed} changed pixels");
            let appearance = match enhanced {
                true => "enhanced",
                false => "original",
            };
            save(&format!("{name}-{appearance}"), &image);
            scene.players.lead_mut().unwrap().flames.reclaim(&mut layer);
        }
    }

    // Freeze the camera and car pose while previewing the flame's flow at 216 km/h.
    // `NFSMW_EXHAUST_FLANK` moves the camera beside the car, where side pipes are seen.
    // `NFSMW_EXHAUST_CHASE` moves it to where the chase camera is, `_SPEED` and `_BOTTLE` change the drive.
    let chase = std::env::var_os("NFSMW_EXHAUST_CHASE").is_some();
    let (eye, target) = match std::env::var_os("NFSMW_EXHAUST_FLANK") {
        _ if chase => (Vec3::new(-6.4, 0.0, 1.9), Vec3::new(0.0, 0.0, 0.9)),
        Some(_) => (Vec3::new(-1.9, -3.2, 0.9), Vec3::new(-0.1, -0.9, 0.3)),
        None => (Vec3::new(-3.5, -1.2, 0.8), Vec3::new(-1.8, 0.0, 0.4)),
    };
    let eye = pose.transform().transform_point3(eye);
    let target = pose.transform().transform_point3(target);
    let frame = FrameParams { view: look_at_mat4(eye, target, Vec3::Z), camera_position: eye, ..base };
    let sequence = std::env::var_os("NFSMW_EXHAUST_SEQUENCE").is_some();
    if sequence {
        let drive = scene.players.lead_mut().unwrap();
        drive.flames.set_enhanced(true);
        let mut car = exhaust::CarState {
            to_world: pose.transform(),
            velocity: pose.transform().transform_vector3(Vec3::X * number("NFSMW_EXHAUST_SPEED", 60.0)),
            gear: 3,
            throttle: 1.0,
            exhaust_load: 1.0,
            nitrous: true,
            bottle: number("NFSMW_EXHAUST_BOTTLE", 1.0),
        };
        let dt = 1.0 / 60.0;
        for index in 0..120 {
            car.nitrous = (15..78).contains(&index);
            car.exhaust_load = f32::from(!(48..54).contains(&index));
            car.gear = 3 + i32::from(index >= 48) + i32::from(index >= 94);
            car.to_world = glam::Mat4::from_translation(car.velocity * (index as f32 * dt)) * pose.transform();
            drive.flames.step(dt, &car);
            drive.flames.advance_visual(dt, car.to_world);
            drive.flames.set_render_pose(pose.transform());
            let mut layer = EffectLayer::default();
            drive.flames.geometry_in_world(eye, (target - eye).normalize(), scene.residency.collision(), &mut layer);
            if !layer.streaks.is_empty() {
                eprintln!("frame {index}: {} ember streaks", layer.streaks.len() / 6);
            }
            let image = capture(&mut renderer, &frame, &instances, &layer);
            save(&format!("flow-{index:03}"), &image);
            if index == 70 && std::env::var_os("NFSMW_EXHAUST_PACK").is_some() {
                measure_pack(&mut renderer, &frame, &instances, &layer, pose.transform());
            }
            if index == 97 && !layer.streaks.is_empty() {
                layer.streaks.clear();
                layer.glows.clear();
                let plain = capture(&mut renderer, &frame, &instances, &layer);
                save("without-embers", &plain);
            }
        }
    }
    if std::env::var_os("NFSMW_EXHAUST_DRIVE_SEQUENCE").is_some() {
        for index in 0..60 {
            scene.update(&mut renderer, &burning, 1.0 / 60.0);
            let (frame, instances) = scene.frame(aspect);
            renderer.render(&frame, instances).unwrap();
            save(&format!("drive-{index:03}"), &renderer.read_output().unwrap().unwrap());
        }
    }

    // The real input path must also stop emission after throttle and NOS are released.
    for _ in 0..30 {
        scene.update(&mut renderer, &idle, 1.0 / 60.0);
    }
    let drive = scene.players.lead_mut().unwrap();
    assert!(!drive.sim_mut().unwrap().telemetry().nos_burning);
    let mut layer = EffectLayer::default();
    drive.flames.geometry(eye, (target - eye).normalize(), &mut layer);
    assert!(layer.flames.iter().all(|v| !v.blue), "no sustained NOS flame after release");

    scene.set_garage_open(true);
    scene.garage.exhaust_preview = true;
    scene.upload_effects(&mut renderer);
    let drive = scene.players.lead_mut().unwrap();
    assert!(!drive.sim_mut().unwrap().telemetry().nos_burning, "preview cannot burn real NOS");
    layer.clear();
    drive.flames.geometry(eye, (target - eye).normalize(), &mut layer);
    assert!(layer.flames.iter().any(|v| v.blue), "F6 preview must emit while physics is idle");
    scene.set_garage_open(false);
    scene.upload_effects(&mut renderer);
    layer.clear();
    scene.players.lead_mut().unwrap().flames.geometry(eye, (target - eye).normalize(), &mut layer);
    assert!(layer.flames.iter().all(|v| !v.blue), "closing F6 removes its preview");
}

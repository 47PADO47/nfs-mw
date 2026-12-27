//! Actual raster checks: weather, moving volume and authored fallback.
use super::*;

#[test]
#[ignore = "needs a GPU"]
fn enhanced_horizon_matches_encoded_scene_fog_and_ignores_authored_cloud_overlays() {
    let _gpu = test_support::serial();
    let Some(mut renderer) = test_support::headless((32, 32)) else { return };
    let red = texture(&mut renderer, "authored cloud overlay", 1, &[255, 0, 0, 255]);
    let meshes = [SkyLayerKind::Base, SkyLayerKind::Cloud3].map(|kind| {
        let material =
            renderer.create_sky_material(&SkyMaterialDesc { kind, diffuse: red, miscellaneous: red }).unwrap();
        mesh(&mut renderer, material, [0.5; 2])
    });
    let mut view = frame();
    view.camera_position = Vec3::Z * 4.0;
    renderer.set_sky_state(SkyState { enhanced: true, ..Default::default() });
    for (fog, expected) in [([0.32, 0.45, 0.6], [82, 115, 153]), ([0.0; 3], [0; 3])] {
        view.clear_color = fog;
        renderer.render(&view, &meshes.map(|m| Instance::new(m, Mat4::IDENTITY))).unwrap();
        let actual = renderer.read_output().unwrap().unwrap().pixel(16, 16).unwrap();
        close(actual, expected);
    }
}

fn image(renderer: &mut Renderer, mesh: blackbox_gfx::MeshHandle, state: SkyState) -> Vec<[u8; 4]> {
    renderer.set_sky_state(state);
    renderer.render(&frame(), &[Instance::new(mesh, Mat4::IDENTITY)]).unwrap();
    let output = renderer.read_output().unwrap().unwrap();
    (0..32).flat_map(|y| (0..32).map(move |x| (x, y))).map(|(x, y)| output.pixel(x, y).unwrap()).collect()
}

#[test]
#[ignore = "needs a GPU"]
fn paired_cloud_light_matches_per_sample_marches_across_the_hemisphere() {
    let _gpu = test_support::serial();
    let mut renderer = test_support::headless((32, 32)).expect("selected GPU must be available");
    let source = texture(&mut renderer, "unused sky", 1, &[255; 4]);
    let material = renderer
        .create_sky_material(&SkyMaterialDesc { kind: SkyLayerKind::Base, diffuse: source, miscellaneous: source })
        .unwrap();
    let mesh = mesh(&mut renderer, material, [0.5; 2]);
    // Coverage jumps force complete maps, including the horizon's longer rays and odd sample counts.
    let maps = |renderer: &mut Renderer| {
        [(0.55, Vec3::Z), (0.75, Vec3::new(0.98, 0.0, 0.2)), (1.0, Vec3::new(0.5, 0.0, 0.86))].map(|(cover, sun)| {
            renderer.set_sky_state(SkyState {
                enhanced: true,
                cloud_coverage: cover,
                scroll: 2.5,
                ..Default::default()
            });
            let view = FrameParams { light_dir: -sun.normalize(), ..frame() };
            renderer.render(&view, &[Instance::new(mesh, Mat4::IDENTITY)]).unwrap();
            let texture = renderer.sky.as_ref().unwrap().cloud_map.view.texture();
            renderer.read_raw_texture(texture, (texture.width(), texture.height()), 8).unwrap()
        })
    };
    let paired = maps(&mut renderer);
    let sky = renderer.sky.as_mut().unwrap();
    sky.cloud_map.reference_lighting(
        &renderer.device,
        &sky.enhanced_shader,
        &renderer.shared.bindings.globals_layout,
        &sky.material_layout,
    );
    for (actual, reference) in paired.iter().zip(maps(&mut renderer)) {
        compare_cloud_maps(actual, &reference);
    }
}

fn compare_cloud_maps(actual: &[u8], reference: &[u8]) {
    let sample = |p: &[u8; 8], c: usize| half::f16::from_le_bytes([p[c * 2], p[c * 2 + 1]]).to_f32();
    let mut opaque = 0;
    let mut outliers = 0;
    let mut error = 0.0_f64;
    let pixels = actual.len() / 8;
    for (a, b) in actual.as_chunks::<8>().0.iter().zip(reference.as_chunks::<8>().0) {
        let t = sample(b, 3);
        assert!((sample(a, 3) - t).abs() <= 0.001, "pairing changed cloud transmittance");
        opaque += usize::from(t < 0.9);
        let mut peak = 0.0_f32;
        for c in 0..3 {
            let delta = (sample(a, c) - sample(b, c)).abs();
            peak = peak.max(delta);
            error += f64::from(delta);
        }
        outliers += usize::from(peak > 0.01);
    }
    let mean = error / (pixels * 3) as f64;
    println!("{opaque} cloudy texels, mean linear RGB error {mean:.6}, {outliers}/{pixels} over 0.01");
    assert!(opaque > pixels / 100, "fixture must contain clouds");
    assert!(mean < 0.001 && outliers < pixels / 100, "cloud lighting drifted from the unpaired reference");
}

#[test]
#[ignore = "needs a GPU"]
fn projected_vertical_mirror_preserves_the_sky_direction_despite_placement_offset() {
    let _gpu = test_support::serial();
    let Some(mut renderer) = test_support::headless((32, 32)) else { return };
    let source = texture(&mut renderer, "unused authored source", 1, &[255; 4]);
    let material = renderer
        .create_sky_material(&SkyMaterialDesc { kind: SkyLayerKind::Base, diffuse: source, miscellaneous: source })
        .unwrap();
    let mesh = mesh(&mut renderer, material, [0.5; 2]);
    let state = SkyState { enhanced: true, cloud_coverage: 0.5, ..Default::default() };
    let expected = image(&mut renderer, mesh, state);
    let mirrored =
        Mat4::from_scale_rotation_translation(Vec3::new(1.0, 1.0, -1.0), glam::Quat::IDENTITY, Vec3::Z * 130.0);
    let mut view = frame();
    view.view = mirrored.inverse();
    renderer.render(&view, &[Instance::new(mesh, mirrored)]).unwrap();
    let output = renderer.read_output().unwrap().unwrap();
    for y in 0..32 {
        for x in 0..32 {
            let actual = output.pixel(x, y).unwrap();
            let expected = expected[(y * 32 + x) as usize];
            for channel in 0..3 {
                assert!(actual[channel].abs_diff(expected[channel]) <= 2, "{actual:?} != {expected:?}");
            }
        }
    }
}

#[test]
#[ignore = "needs a GPU"]
fn enhanced_sky_weather_wind_and_authored_fallback_remain_independent() {
    let _gpu = test_support::serial();
    let Some(mut renderer) = test_support::headless((32, 32)) else { return };
    let source = texture(&mut renderer, "authored red", 1, &[255, 0, 0, 255]);
    let material = renderer
        .create_sky_material(&SkyMaterialDesc { kind: SkyLayerKind::Base, diffuse: source, miscellaneous: source })
        .unwrap();
    let mesh = mesh(&mut renderer, material, [0.5; 2]);
    let clear = SkyState { enhanced: true, ..Default::default() };
    let covered = SkyState { cloud_coverage: 1.0, ..clear };
    let a = image(&mut renderer, mesh, clear);
    let b = image(&mut renderer, mesh, covered);
    let c = image(&mut renderer, mesh, SkyState { scroll: 900.0, ..covered });
    for (name, sky) in [("still", &b), ("moved on", &c)] {
        let bluest = sky.iter().map(|p| i32::from(p[2]) - i32::from(p[0])).max().unwrap();
        assert!(bluest < 24, "blue shows through a full overcast ({name}): {bluest}");
    }
    assert!(a.iter().zip(&b).filter(|(a, b)| a != b).count() > 512, "weather must change the sky");
    assert!(b.iter().zip(&c).filter(|(a, b)| a != b).count() > 128, "wind must move volumetric density");
    assert!(a.iter().all(|p| p[3] == 255), "sky must remain opaque");
    assert!(a.iter().any(|p| p[2] > p[0]), "clear sky must contain blue scattering");
    let original = image(&mut renderer, mesh, SkyState::default());
    assert!(original.iter().all(|p| p[0] > 250 && p[1] < 3 && p[2] < 3));
    assert_eq!(a, image(&mut renderer, mesh, clear), "switching back must be deterministic");
}

#[test]
#[ignore = "needs a GPU"]
fn cloud_lighting_is_shared_between_views_and_invalidated_by_weather_sun_wind_and_large_moves() {
    let _gpu = test_support::serial();
    let Some(mut renderer) = test_support::headless((32, 32)) else { return };
    let source = texture(&mut renderer, "unused authored source", 1, &[255; 4]);
    let material = renderer
        .create_sky_material(&SkyMaterialDesc { kind: SkyLayerKind::Base, diffuse: source, miscellaneous: source })
        .unwrap();
    let mesh = mesh(&mut renderer, material, [0.5; 2]);
    let state = SkyState { enhanced: true, cloud_coverage: 0.5, ..Default::default() };
    let mut view = frame();
    let commands = [Instance::new(mesh, Mat4::IDENTITY)];
    renderer.set_sky_state(state);
    renderer.render(&view, &commands).unwrap();
    assert_eq!(renderer.sky.as_ref().unwrap().cloud_map.updates, 1);
    // Cubemap faces / mirror directions and nearby eyes must reuse the cloud march.
    view.view = Mat4::from_rotation_z(0.5);
    view.camera_position = Vec3::new(3.0, 2.0, 1.0);
    renderer.render(&view, &commands).unwrap();
    assert_eq!(renderer.sky.as_ref().unwrap().cloud_map.updates, 1);
    view.camera_position = Vec3::X * 100.0;
    renderer.render(&view, &commands).unwrap();
    assert_eq!(renderer.sky.as_ref().unwrap().cloud_map.updates, 2);
    view.light_dir = Vec3::new(-1.0, 0.0, -0.2).normalize();
    renderer.render(&view, &commands).unwrap();
    assert_eq!(renderer.sky.as_ref().unwrap().cloud_map.updates, 3);
    renderer.set_sky_state(SkyState { scroll: 0.002, ..state });
    renderer.render(&view, &commands).unwrap();
    assert_eq!(renderer.sky.as_ref().unwrap().cloud_map.updates, 4, "no fixed-rate wind updates");
    renderer.set_sky_state(SkyState { scroll: 0.002, cloud_coverage: 1.0, ..state });
    renderer.render(&view, &commands).unwrap();
    assert_eq!(renderer.sky.as_ref().unwrap().cloud_map.updates, 5);
    renderer.set_sky_state(SkyState::default());
    renderer.render(&view, &commands).unwrap();
    assert_eq!(renderer.sky.as_ref().unwrap().cloud_map.updates, 5, "authored sky never generates clouds");
    renderer.set_sky_state(SkyState { sky_wind_speed: 0.0, ..state });
    renderer.render(&view, &commands).unwrap();
    let stopped = renderer.read_output().unwrap().unwrap();
    assert_eq!(renderer.sky.as_ref().unwrap().cloud_map.updates, 6);
    renderer.set_sky_state(SkyState { scroll: 200.0, sky_wind_speed: 0.0, ..state });
    renderer.render(&view, &commands).unwrap();
    assert_eq!(renderer.sky.as_ref().unwrap().cloud_map.updates, 6, "zero speed holds the cloud field");
    assert_eq!(stopped, renderer.read_output().unwrap().unwrap());
    renderer.set_sky_state(SkyState { sky_wind_speed: 0.0, sky_brightness: 0.25, ..state });
    renderer.render(&view, &commands).unwrap();
    assert_eq!(renderer.sky.as_ref().unwrap().cloud_map.updates, 6, "exposure does not require another march");
    let dim = renderer.read_output().unwrap().unwrap();
    assert_ne!(stopped, dim, "brightness previews immediately");
    renderer.set_sky_state(SkyState { sky_wind_speed: 0.0, sky_brightness: 0.05, ..state });
    renderer.render(&view, &commands).unwrap();
    assert_ne!(dim, renderer.read_output().unwrap().unwrap(), "night brightness below 0.25 must not be clamped");
    assert_eq!(renderer.sky.as_ref().unwrap().cloud_map.updates, 6);
}

#[test]
#[ignore = "needs a GPU"]
fn low_sun_warms_the_sunward_horizon_without_warming_the_noon_sky() {
    let _gpu = test_support::serial();
    let Some(mut renderer) = test_support::headless((32, 32)) else { return };
    let source = texture(&mut renderer, "unused authored source", 1, &[255; 4]);
    let material = renderer
        .create_sky_material(&SkyMaterialDesc { kind: SkyLayerKind::Base, diffuse: source, miscellaneous: source })
        .unwrap();
    let mesh = mesh(&mut renderer, material, [0.5; 2]);
    renderer.set_sky_state(SkyState { enhanced: true, ..Default::default() });
    let commands = [Instance::new(mesh, Mat4::IDENTITY)];
    let mut view = frame();
    view.camera_position = Vec3::Z * 0.45;
    renderer.render(&view, &commands).unwrap();
    let noon = renderer.read_output().unwrap().unwrap().pixel(31, 16).unwrap();
    view.light_dir = -Vec3::new(0.986, 0.0, 0.16).normalize();
    renderer.render(&view, &commands).unwrap();
    let low = renderer.read_output().unwrap().unwrap().pixel(31, 16).unwrap();
    assert!(noon[2] > noon[0], "noon should remain blue: {noon:?}");
    assert!(low[0] > low[2], "the low-sun horizon should be warm: {low:?}");
}

#[test]
#[ignore = "needs a GPU"]
fn a_clear_day_is_hazy_and_a_low_sun_leaves_the_air_clean() {
    let _gpu = test_support::serial();
    let Some(mut renderer) = test_support::headless((32, 32)) else { return };
    let source = texture(&mut renderer, "unused authored source", 1, &[255; 4]);
    let material = renderer
        .create_sky_material(&SkyMaterialDesc { kind: SkyLayerKind::Base, diffuse: source, miscellaneous: source })
        .unwrap();
    let mesh = mesh(&mut renderer, material, [0.5; 2]);
    renderer.set_sky_state(SkyState { enhanced: true, ..Default::default() });
    let mut view = frame();
    view.camera_position = Vec3::NEG_Z;
    let linear = |value: u8| ((f32::from(value) / 255.0 + 0.055) / 1.055).powf(2.4);
    // How much more blue than red light there is high in the sky, across from the sun.
    let mut blue = |sun: Vec3| {
        view.light_dir = -sun.normalize();
        renderer.render(&view, &[Instance::new(mesh, Mat4::IDENTITY)]).unwrap();
        let [red, _, blue, _] = renderer.read_output().unwrap().unwrap().pixel(4, 16).unwrap();
        linear(blue) / linear(red)
    };
    let [noon, evening] = [Vec3::new(0.5, 0.0, 0.9), Vec3::new(0.99, 0.0, 0.10)].map(&mut blue);
    assert!((1.6..3.0).contains(&noon), "noon {noon}");
    assert!(evening > 4.0, "evening {evening}");
    // The day passes without a step.
    let day: Vec<_> = (0..=40).map(|i| blue(Vec3::new(1.0, 0.0, 0.10 + 0.01 * i as f32))).collect();
    assert!(day.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 0.6), "{day:?}");
}

#[test]
#[ignore = "needs a GPU"]
fn solar_disk_retains_sdr_contrast_and_survives_hdr_sdr_switching() {
    use crate::gpu::post::display::Mapping;
    let _gpu = test_support::serial();
    let Some(mut renderer) = test_support::headless((64, 64)) else { return };
    let source = texture(&mut renderer, "unused authored source", 1, &[255; 4]);
    let material = renderer
        .create_sky_material(&SkyMaterialDesc { kind: SkyLayerKind::Base, diffuse: source, miscellaneous: source })
        .unwrap();
    let mesh = mesh(&mut renderer, material, [0.5; 2]);
    let sun = Vec3::new(0.98, 0.0, 0.2).normalize();
    let model =
        Mat4::from_quat(glam::Quat::from_rotation_arc(Vec3::Z, sun)) * Mat4::from_scale(Vec3::new(0.02, 0.02, 1.0));
    let mut view = frame();
    view.view = model.inverse();
    view.light_dir = -sun;
    // A deliberately over-range haze fixture recreates clipping of bright cloud/sky light.
    view.clear_color = [2.0; 3];
    let commands = [Instance::new(mesh, model)];
    renderer.set_sky_state(SkyState { enhanced: true, ..Default::default() });
    renderer.render(&view, &commands).unwrap();
    let sdr = renderer.read_output().unwrap().unwrap();
    let disk = sdr.pixel(32, 32).unwrap();
    let haze = sdr.pixel(32, 50).unwrap();
    assert!((0..3).all(|c| disk[c] > haze[c] + 8), "disk {disk:?} must stand out from bright haze {haze:?}");
    renderer.post.set_display(&renderer.device, Some(Mapping { peak: 8.0, white: 203.0, linear: true }));
    renderer.refresh_targets();
    let hdr = renderer.capture_hdr_linear(64, 64, &view, &commands).unwrap();
    assert!(hdr.iter().flatten().all(|v| v.is_finite()));
    assert!(hdr[32 * 64 + 32][0] > 1.0, "HDR must retain above-white radiance");
    renderer.post.set_display(&renderer.device, None);
    renderer.refresh_targets();
    renderer.render(&view, &commands).unwrap();
    let restored = renderer.read_output().unwrap().unwrap();
    assert_eq!(sdr, restored, "switching back must restore the exact SDR sky without stale state");
}

#[test]
#[ignore = "needs a GPU"]
fn celestial_moon_is_visible_and_does_not_change_the_day_sky() {
    let _gpu = test_support::serial();
    let Some(mut renderer) = test_support::headless((32, 32)) else { return };
    let source = texture(&mut renderer, "celestial sky", 1, &[255; 4]);
    let material = renderer
        .create_sky_material(&SkyMaterialDesc { kind: SkyLayerKind::Base, diffuse: source, miscellaneous: source })
        .unwrap();
    let mesh = mesh(&mut renderer, material, [0.5; 2]);
    let sky = SkyState {
        enhanced: true,
        celestial_sun: Some([0.0, 0.0, -1.0]),
        moon_direction: [0.03125, -0.03125, 0.5],
        night_amount: 0.0,
        ..Default::default()
    };
    let dark = image(&mut renderer, mesh, sky);
    let moon = image(&mut renderer, mesh, SkyState { night_amount: 1.0, ..sky });
    assert_ne!(dark, moon, "the night sky must contain visible celestial light");
    assert_eq!(dark, image(&mut renderer, mesh, sky));
    let overcast = SkyState { night_amount: 1.0, cloud_coverage: 0.95, ..sky };
    let hidden = SkyState {
        celestial_sun: Some([0.95, 0.0, -0.25]),
        moon_direction: [0.0, 0.0, -1.0],
        sky_sun_brightness: 3.0,
        ..overcast
    };
    let grey = image(&mut renderer, mesh, overcast);
    assert!(grey.iter().any(|pixel| pixel[2] > 0), "overcast still has atmospheric fill");
    assert_eq!(grey, image(&mut renderer, mesh, hidden), "overcast hides the moon and the sun is below twilight");
    // By day the cycle path (its own sun, a moon, zero night) must draw the old sky exactly. The test frame's light
    // points straight down, so the old path's sun is the zenith.
    for coverage in [0.0, 0.5] {
        let old = SkyState { enhanced: true, cloud_coverage: coverage, ..Default::default() };
        let cycle = SkyState { celestial_sun: Some([0.0, 0.0, 1.0]), moon_direction: [0.3, 0.2, 0.5], ..old };
        let expected = image(&mut renderer, mesh, old);
        assert_eq!(expected, image(&mut renderer, mesh, cycle), "cycle day sky differs at coverage {coverage}");
    }
}

#[test]
#[ignore = "needs a GPU"]
fn reflection_faces_do_not_march_extra_cloud_bands() {
    use blackbox_gfx::{ReflectionQuality, ReflectionScene, RenderBackend};
    let _gpu = test_support::serial();
    let Some(mut renderer) = test_support::headless((32, 32)) else { return };
    let source = texture(&mut renderer, "unused authored source", 1, &[255; 4]);
    let material = renderer
        .create_sky_material(&SkyMaterialDesc { kind: SkyLayerKind::Base, diffuse: source, miscellaneous: source })
        .unwrap();
    let mesh = mesh(&mut renderer, material, [0.5; 2]);
    let commands = [Instance::new(mesh, Mat4::IDENTITY)];
    let state = SkyState { enhanced: true, cloud_coverage: 0.6, ..Default::default() };
    let mut view = frame();
    let draw = |renderer: &mut Renderer, view: &FrameParams, frame: u32| {
        renderer.set_sky_state(SkyState { scroll: 0.01 * frame as f32, ..state });
        renderer.set_reflection_scene(Some(ReflectionScene {
            sun_shadows: false,
            fade_distance: None,
            origin: Vec3::ZERO,
            quality: ReflectionQuality::Low,
            frame: *view,
            faces: [&commands; 6],
            refresh: 0b111,
        }));
        renderer.render(view, &commands).unwrap();
        renderer.sky.as_ref().unwrap().cloud_map.updates
    };
    let built = draw(&mut renderer, &view, 0);
    for frame in 1..=8 {
        // The eye also moves past the full-march distance: bands in turn already follow it.
        view.camera_position.x += 40.0;
        assert_eq!(draw(&mut renderer, &view, frame), built + u64::from(frame), "one band a frame, whatever the views");
    }
}

//! Synthetic material isolation and shadow/linear-probe contracts.
use super::*;
use blackbox_gfx::SurfaceKind;

#[test]
#[ignore = "needs a GPU"]
fn emissive_surface_remains_visible_without_external_light() {
    let _serial = test_support::serial();
    let Some(mut r) = test_support::headless(SIZE) else { return };
    environment(&mut r, 0);
    rig(&mut r, 0.0);
    let desc = layer(SurfaceKind::Emissive, 0.2, 0.0);
    let lit = mesh(&mut r, desc);
    let dark = mesh(&mut r, GlossyMaterial { surface: None, ..desc });
    assert!(center(&r.capture(96, 96, &frame(), &lit).unwrap()) > 100);
    assert_eq!(center(&r.capture(96, 96, &frame(), &dark).unwrap()), 0);
}

fn layer(kind: SurfaceKind, roughness: f32, coat: f32) -> GlossyMaterial {
    GlossyMaterial {
        surface: Some(GlossySurface { kind, roughness, coat }),
        envmap_min: 0.0,
        specular_min: [0.0; 3],
        ..material(roughness)
    }
}

fn environment(r: &mut Renderer, value: u8) {
    let face = [value, value, value, 255].repeat(64);
    r.set_environment_faces(8, [&face; 6]);
}

#[test]
#[ignore = "needs a GPU"]
fn white_environment_resolves_the_integrated_conductor_response() {
    let _serial = test_support::serial();
    let mut r = test_support::headless(SIZE).expect("GPU adapter");
    environment(&mut r, 255);
    rig(&mut r, 0.0);
    // At normal incidence the black-tinted conductor has F0 = 0.65 * (1 - 0.35).
    // For unit roughness its Smith single-scatter integral is approximately 1 - ln 2.
    let f0 = 0.65 * 0.65;
    for (width, expected) in [(0.08, f0), (1.0, f0 * (1.0 - std::f32::consts::LN_2))] {
        let instances = mesh(&mut r, layer(SurfaceKind::Conductor, width, 0.0));
        let sample = linear(center(&r.capture(96, 96, &frame(), &instances).unwrap()));
        assert!((sample - expected).abs() < 0.012, "roughness {width}: {sample} vs {expected}");
    }
}

#[test]
#[ignore = "needs a GPU"]
fn shadowed_car_diffuse_retains_color_without_inventing_fill_or_lifting_direct_light() {
    let _serial = test_support::serial();
    let Some(mut r) = test_support::headless(SIZE) else { return };
    environment(&mut r, 0);
    let desc = GlossyMaterial { diffuse_min: [0.4, 0.18, 0.08, 1.0], ..layer(SurfaceKind::Diffuse, 0.65, 0.0) };
    let opted = mesh_draw(&mut r, desc, 32, BlendMode::Opaque);
    let old = mesh_draw(&mut r, GlossyMaterial { surface: None, ..desc }, 32, BlendMode::Opaque);
    let lighting = LightingRig {
        lights: [
            DirectionalLight::new(Vec3::Z, Vec3::ZERO),
            DirectionalLight::new(Vec3::Z, Vec3::splat(0.25)),
            DirectionalLight::new(Vec3::Z, Vec3::ZERO),
        ],
        ambient: Vec3::ZERO,
        ..Default::default()
    };
    r.set_lighting_rig(&lighting);
    let improved = r.capture(96, 96, &frame(), &opted).unwrap();
    let legacy = r.capture(96, 96, &frame(), &old).unwrap();
    assert!(
        center(&improved) > center(&legacy) * 2 + 2,
        "indirect color: {} -> {}",
        center(&legacy),
        center(&improved)
    );
    rig(&mut r, 0.0);
    assert_eq!(center(&r.capture(96, 96, &frame(), &opted).unwrap()), 0, "zero light must stay black");
    rig(&mut r, 0.7);
    assert_eq!(
        r.capture(96, 96, &frame(), &opted).unwrap(),
        r.capture(96, 96, &frame(), &old).unwrap(),
        "direct diffuse is preserved when no indirect light is present"
    );
}

#[test]
#[ignore = "needs a GPU"]
fn carbon_metal_and_rubber_have_distinct_coat_and_reflection_responses() {
    let _serial = test_support::serial();
    let Some(mut r) = test_support::headless(SIZE) else { return };
    rig(&mut r, 0.0);
    environment(&mut r, 200);
    r.set_render_experiments(RenderExperiments { clearcoat: true, ..Default::default() });
    let mut values = Vec::new();
    for (kind, roughness, coat) in
        [(SurfaceKind::Conductor, 0.27, 0.0), (SurfaceKind::Composite, 0.38, 0.85), (SurfaceKind::Rubber, 0.88, 0.0)]
    {
        let instances = mesh(&mut r, layer(kind, roughness, coat));
        let on = r.capture(96, 96, &frame(), &instances).unwrap();
        values.push(center(&on));
        r.set_render_experiments(RenderExperiments::default());
        let off = r.capture(96, 96, &frame(), &instances).unwrap();
        if kind != SurfaceKind::Composite {
            assert_eq!(on, off, "bare metal/rubber have no extra coat");
        }
        if kind == SurfaceKind::Composite {
            assert!(center(&on) > center(&off) + 5);
        }
        r.set_render_experiments(RenderExperiments { clearcoat: true, ..Default::default() });
    }
    assert!(values[0] > values[1] + 30 && values[1] > values[2] + 5, "metal/carbon/rubber: {values:?}");
}

#[test]
#[ignore = "needs a GPU"]
fn glass_preserves_tint_and_strengthens_reflections_at_grazing_without_global_coat() {
    let _serial = test_support::serial();
    let Some(mut r) = test_support::headless(SIZE) else { return };
    rig(&mut r, 0.0);
    r.set_lighting_rig(&LightingRig {
        ambient: Vec3::splat(0.4),
        ..LightingRig { lights: [DirectionalLight::new(Vec3::Z, Vec3::ZERO); 3], ..Default::default() }
    });
    environment(&mut r, 180);
    let desc = GlossyMaterial { diffuse_min: [0.1, 0.7, 0.1, 0.4], ..layer(SurfaceKind::Glass, 0.10, 0.0) };
    let mut instances = mesh_draw(&mut r, desc, 128, BlendMode::AlphaBlend);
    let front = r.capture(96, 96, &frame(), &instances).unwrap();
    let at = (48 * 96 + 48) * 4;
    assert!(front[at + 1] > front[at] + 15, "green tint must survive: {:?}", &front[at..at + 4]);
    r.set_render_experiments(RenderExperiments { clearcoat: true, ..Default::default() });
    assert_eq!(front, r.capture(96, 96, &frame(), &instances).unwrap());
    instances[0].transform = Mat4::from_rotation_y(70f32.to_radians());
    assert!(center(&r.capture(96, 96, &frame(), &instances).unwrap()) > center(&front) + 20);
}

#[test]
#[ignore = "needs a GPU"]
fn new_layers_filter_probe_energy_in_linear_light() {
    let _serial = test_support::serial();
    let Some(mut r) = test_support::headless(SIZE) else { return };
    rig(&mut r, 0.0);
    let instances = mesh(&mut r, layer(SurfaceKind::Conductor, 0.8, 0.0));
    environment(&mut r, 125);
    let uniform = center(&r.capture(96, 96, &frame(), &instances).unwrap());
    let face: Vec<_> = (0..128 * 128)
        .flat_map(|i| match ((i % 128) / 4 + (i / 128) / 4) & 1 {
            0 => [20u8, 20, 20, 255],
            _ => [230, 230, 230, 255],
        })
        .collect();
    r.set_environment_faces(128, [&face; 6]);
    let checker = r.capture(96, 96, &frame(), &instances).unwrap();
    assert!(
        center(&checker) > uniform + 12,
        "linear averaging must retain bright samples: {uniform} -> {}",
        center(&checker)
    );
    assert_eq!(checker, r.capture(96, 96, &frame(), &instances).unwrap(), "fixed inputs must not shimmer");
}

#[test]
#[ignore = "needs a GPU"]
fn paint_layers_are_distinct_and_all_classes_restore_legacy_and_ignore_original_modes() {
    let _serial = test_support::serial();
    let Some(mut r) = test_support::headless(SIZE) else { return };
    rig(&mut r, 0.0);
    environment(&mut r, 150);
    let mut paint_values = Vec::new();
    for kind in [
        SurfaceKind::Coated,
        SurfaceKind::Metallic,
        SurfaceKind::Pearl,
        SurfaceKind::Conductor,
        SurfaceKind::TintedChrome,
        SurfaceKind::Glass,
        SurfaceKind::Composite,
        SurfaceKind::PaintedMetal,
        SurfaceKind::Rubber,
    ] {
        let desc = GlossyMaterial { diffuse_min: [0.5, 0.2, 0.1, 1.0], ..layer(kind, 0.32, 0.7) };
        let instances = mesh(&mut r, desc);
        r.set_render_experiments(RenderExperiments { clearcoat: true, ..Default::default() });
        let response = r.capture(96, 96, &frame(), &instances).unwrap();
        if matches!(kind, SurfaceKind::Coated | SurfaceKind::Metallic | SurfaceKind::Pearl) {
            paint_values.push(center(&response));
        }
        r.set_render_experiments(RenderExperiments { paint_response: false, clearcoat: true, ..Default::default() });
        let old = mesh(&mut r, GlossyMaterial { surface: None, ..desc });
        assert_eq!(r.capture(96, 96, &frame(), &instances).unwrap(), r.capture(96, 96, &frame(), &old).unwrap());
        r.set_render_experiments(RenderExperiments { clearcoat: true, ..Default::default() });
        for model in [GlossyModel::VertexLit, GlossyModel::Shadowed] {
            let original = mesh(&mut r, GlossyMaterial { model, ..desc });
            let reference = mesh(&mut r, GlossyMaterial { model, surface: None, ..desc });
            assert_eq!(
                r.capture(96, 96, &frame(), &original).unwrap(),
                r.capture(96, 96, &frame(), &reference).unwrap()
            );
        }
    }
    assert!(
        paint_values[1] > paint_values[0] + 3 && paint_values[2] > paint_values[0] + 3,
        "paint layers: {paint_values:?}"
    );
}

#[test]
#[ignore = "needs a GPU"]
fn opaque_coat_coverage_changes_the_highlight_at_equal_pigment() {
    use blackbox_gfx::{PixelFormat, TextureDesc};

    let _serial = test_support::serial();
    let Some(mut r) = test_support::headless(SIZE) else { return };
    rig(&mut r, 0.06);
    environment(&mut r, 0);
    r.set_render_experiments(RenderExperiments { clearcoat: true, ..Default::default() });
    let mut peaks = Vec::new();
    for (masked, coverage) in [(false, 255u8), (true, 0), (true, 128), (true, 255)] {
        let desc = GlossyMaterial { coat_mask: masked, ..layer(SurfaceKind::Legacy, 0.52, 0.25) };
        let handle = r.create_glossy_material(&desc);
        let pixel = [30, 30, 30, coverage];
        let texture = r.create_texture(&TextureDesc {
            label: "paint coverage",
            width: 1,
            height: 1,
            format: PixelFormat::Rgba8,
            mips: vec![&pixel],
        });
        let mut quad = MeshBuilder::new();
        quad.state(Some(texture), BlendMode::Opaque, Shading::Glossy(handle));
        quad.flat_quad(
            [
                Vec3::new(-2.0, -2.0, 0.0),
                Vec3::new(2.0, -2.0, 0.0),
                Vec3::new(2.0, 2.0, 0.0),
                Vec3::new(-2.0, 2.0, 0.0),
            ],
            [128, 128, 128, 255],
        );
        let instance = Instance::new(quad.finish().upload(&mut r, "satin panel"), Mat4::IDENTITY);
        peaks.push(center(&r.capture(96, 96, &frame(), &[instance]).unwrap()));
    }
    assert_eq!(peaks[0], peaks[1], "uncovered paint matches unmasked satin");
    assert!(peaks[1] < peaks[2] && peaks[2] < peaks[3], "coverage and peak {peaks:?}");
}

#[test]
#[ignore = "needs a GPU"]
fn surface_water_changes_exposed_paint_and_dries_back_to_the_same_finish() {
    let _serial = test_support::serial();
    let Some(mut r) = test_support::headless(SIZE) else { return };
    rig(&mut r, 0.06);
    environment(&mut r, 90);
    r.set_render_experiments(RenderExperiments { enhanced_wet_surfaces: true, clearcoat: true, ..Default::default() });
    let desc = layer(SurfaceKind::Legacy, 0.52, 0.25);
    let paint = mesh(&mut r, GlossyMaterial { wettable: true, ..desc });
    let trim = mesh(&mut r, desc);
    let dry = r.capture(96, 96, &frame(), &paint).unwrap();
    r.set_surface_water(blackbox_gfx::SurfaceWater { car_wet: 1.0, ..Default::default() });
    let wet = r.capture(96, 96, &frame(), &paint).unwrap();
    assert!(center(&wet) > center(&dry), "the wet top panel catches a sharper highlight");
    assert_eq!(dry, r.capture(96, 96, &frame(), &trim).unwrap());
    r.set_surface_water(Default::default());
    assert_eq!(dry, r.capture(96, 96, &frame(), &paint).unwrap());
}

#[test]
#[ignore = "needs a GPU"]
fn runoff_moves_on_parked_glass_and_responds_to_vehicle_speed() {
    let _serial = test_support::serial();
    let Some(mut r) = test_support::headless(SIZE) else { return };
    let face: Vec<u8> = (0..64 * 64).flat_map(|i| [if (i / 3) % 2 == 0 { 200 } else { 35 }, 75, 90, 255]).collect();
    r.set_environment_faces(64, [&face; 6]);
    rig(&mut r, 0.8);
    r.set_render_experiments(RenderExperiments { enhanced_wet_surfaces: true, ..Default::default() });
    let mut view = frame();
    view.projection = Projection::PerspectiveInfiniteReverse { fov_y: 0.055, aspect: 1.0, near: 0.1 };
    let glass = layer(SurfaceKind::Glass, 0.1, 0.0);
    let mut pane = mesh(&mut r, glass);
    pane[0].transform = Mat4::from_rotation_x(0.75);
    let mut capture = |time, speed, car_wet, car_rain| {
        pane[0].forward_speed = speed;
        r.set_surface_water(blackbox_gfx::SurfaceWater { car_wet, time, car_rain, ..Default::default() });
        r.capture(96, 96, &view, &pane).unwrap()
    };
    let parked = capture(1.0, 0.0, 1.0, 0.0);
    assert!(parked != capture(2.5, 0.0, 1.0, 0.0));
    assert!(parked != capture(1.0, 20.0, 1.0, 0.0));
    assert!(capture(1.0, 0.0, 0.0, 0.0) == capture(2.5, 20.0, 0.0, 0.0));
    let struck = capture(1.0, 0.0, 1.0, 1.0);
    assert!(struck != parked, "rain that falls on the car shows on it");
    assert!(struck != capture(1.05, 0.0, 1.0, 1.0), "and changes within a few frames");
}

#[test]
#[ignore = "needs a GPU"]
fn water_on_paint_gathers_runs_with_the_wind_and_leaves_it_dry_as_before() {
    let _serial = test_support::serial();
    let Some(mut r) = test_support::headless(SIZE) else { return };
    let face: Vec<u8> = (0..64 * 64).flat_map(|i| [if (i / 64) % 9 < 4 { 220 } else { 30 }, 90, 110, 255]).collect();
    r.set_environment_faces(64, [&face; 6]);
    rig(&mut r, 0.6);
    r.set_render_experiments(RenderExperiments { enhanced_wet_surfaces: true, clearcoat: true, ..Default::default() });
    let mut view = frame();
    view.projection = Projection::PerspectiveInfiniteReverse { fov_y: 0.055, aspect: 1.0, near: 0.1 };
    let paint =
        GlossyMaterial { wettable: true, diffuse_min: [0.5, 0.2, 0.1, 1.0], ..layer(SurfaceKind::Coated, 0.2, 0.7) };
    let mut panel = mesh(&mut r, paint);
    // Tilted, so that the sun's own image does not wash the whole view out.
    panel[0].transform = Mat4::from_rotation_x(0.75);
    let mut capture = |car_wet, car_flow, speed| {
        panel[0].forward_speed = speed;
        r.set_surface_water(blackbox_gfx::SurfaceWater { car_wet, car_flow, dampness: 1.0, ..Default::default() });
        r.capture(96, 96, &view, &panel).unwrap()
    };
    let changed = |a: &[u8], b: &[u8]| a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a != b).count();
    let dry = capture(0.0, 0.0, 0.0);
    assert_eq!(dry, capture(0.0, 3.0, 60.0), "a dry car on a wet road is untouched");
    let (damp, soaked) = (capture(0.3, 0.0, 0.0), capture(1.0, 0.0, 0.0));
    let drops = [changed(&dry, &damp), changed(&dry, &soaked), changed(&damp, &soaked)];
    assert!(drops[2] > 200, "more water brings more drops: {drops:?}");
    assert_eq!(soaked, capture(1.0, 3.0, 0.0), "drops on a car that stands still hold on");
    assert!(changed(&capture(1.0, 0.0, 60.0), &capture(1.0, 0.03, 60.0)) > 50, "at speed they run back");
}

/// What the layered paint of `paint_layers.wgsl` promises, one paint beside the other under the same light.
#[test]
#[ignore = "needs a GPU"]
fn layered_paints_differ_keep_their_hue_and_stay_black_without_light() {
    let _serial = test_support::serial();
    let Some(mut r) = test_support::headless(SIZE) else { return };
    let options = RenderExperiments { clearcoat: true, layered_paint: true, ..Default::default() };
    r.set_render_experiments(options);
    let paint = |kind, roughness, coat| GlossyMaterial {
        diffuse_min: [0.7, 0.15, 0.1, 1.0],
        wettable: true,
        ..layer(kind, roughness, coat)
    };
    let paints = [
        paint(SurfaceKind::Coated, 0.24, 1.0),
        paint(SurfaceKind::Metallic, 0.32, 0.9),
        paint(SurfaceKind::Pearl, 0.30, 0.9),
        paint(SurfaceKind::Legacy, 0.52, 0.25),
    ];
    let mut seen = Vec::new();
    for desc in paints {
        let instances = mesh(&mut r, desc);
        environment(&mut r, 0);
        rig(&mut r, 0.0);
        assert_eq!(center(&r.capture(96, 96, &frame(), &instances).unwrap()), 0, "no light, no colour");
        environment(&mut r, 170);
        // From the side, so that the mirror image of the light is not in the sample.
        r.set_lighting_rig(&LightingRig {
            lights: [
                DirectionalLight::new(Vec3::new(0.8, 0.0, 0.6), Vec3::splat(0.8)),
                DirectionalLight::new(Vec3::Z, Vec3::ZERO),
                DirectionalLight::new(Vec3::Z, Vec3::ZERO),
            ],
            ambient: Vec3::ZERO,
            ..Default::default()
        });
        let picture = r.capture(96, 96, &frame(), &instances).unwrap();
        let at = (48 * 96 + 48) * 4;
        let [red, green, blue] = [picture[at], picture[at + 1], picture[at + 2]].map(i32::from);
        assert!(red > green + 25 && red > blue + 25, "the paint keeps its red: {:?}", &picture[at..at + 4]);
        assert!(!seen.contains(&picture), "every paint has its own look");
        seen.push(picture);
        // The older response is one switch away and ignores the new marker on covers.
        r.set_render_experiments(RenderExperiments { layered_paint: false, ..options });
        let older = r.capture(96, 96, &frame(), &instances).unwrap();
        assert_ne!(Some(&older), seen.last());
        r.set_render_experiments(options);
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_clear_cover_changes_only_with_layered_paint() {
    let _serial = test_support::serial();
    let Some(mut r) = test_support::headless(SIZE) else { return };
    environment(&mut r, 200);
    rig(&mut r, 0.6);
    let plain = GlossyMaterial { surface: None, ..material(0.2) };
    let plain_mesh = mesh(&mut r, plain);
    let cover_mesh = mesh(&mut r, GlossyMaterial { clear_cover: true, ..plain });
    let options = RenderExperiments { clearcoat: true, ..Default::default() };
    for layered in [false, true] {
        r.set_render_experiments(RenderExperiments { layered_paint: layered, ..options });
        let [a, b] = [&plain_mesh, &cover_mesh].map(|m| r.capture(96, 96, &frame(), m).unwrap());
        assert_eq!(a == b, !layered);
    }
}

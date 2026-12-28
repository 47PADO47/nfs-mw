//! Authored leaf normals describe lighting, not the cutout card's contact plane.
use crate::{Renderer, gpu::test_support};
use blackbox_gfx::{
    AoQuality, AoSettings, BlendMode, FrameParams, GraphicsSettings, Instance, LightingDebug, PixelFormat, Projection,
    RenderBackend, RenderExperiments, Shading, SkyLayerKind, SkyMaterialDesc, SkyState, SurfaceLight, TextureDesc,
};
use blackbox_gfx_testkit::mesh::MeshBuilder;
use glam::{Mat4, Vec3};

#[test]
#[ignore = "requires a real GPU"]
fn backlit_leaves_transmit_light_only_with_enhanced_skylight() {
    let _serial = test_support::serial();
    let mut r = test_support::headless((240, 160)).expect("foliage GPU");
    let (mut frame, _, _) = super::tests::scene(&mut r);
    let mut card = MeshBuilder::new();
    card.state(None, BlendMode::Opaque, Shading::Tree);
    card.flat_quad(
        [
            Vec3::new(-15.0, -15.0, 0.0),
            Vec3::new(15.0, -15.0, 0.0),
            Vec3::new(15.0, 15.0, 0.0),
            Vec3::new(-15.0, 15.0, 0.0),
        ],
        [128; 4],
    );
    let mut card = card.finish();
    let mut leaves = |normal: Vec3| {
        for vertex in &mut card.vertices {
            vertex.normal = normal.to_array();
        }
        [Instance::new(card.upload(&mut r, "foliage"), Mat4::IDENTITY)]
    };
    let (backlit, sunlit) = (leaves(frame.light_dir), leaves(-frame.light_dir));
    frame.surface_light = Some(SurfaceLight {
        ambient: [0.0; 3],
        ambient_alpha: 1.0,
        diffuse: [0.7; 3],
        specular: [0.0; 3],
        specular_power: 1.0,
        reflection_scale: 0.0,
        reflective_specular_scale: 1.0,
        shadow_strength: 1.0,
    });
    let mut draw = |leaves: &[Instance], world_skylight, world_skylight_strength, night| {
        r.set_night_blend(Some(night));
        r.set_render_experiments(RenderExperiments {
            original_world_materials: true,
            world_skylight,
            world_skylight_strength,
            ..Default::default()
        });
        r.capture(240, 160, &frame, leaves).unwrap()
    };
    let legacy = draw(&backlit, false, 0.65, 0.0);
    assert_eq!(legacy, draw(&backlit, true, 0.0, 0.0));
    let enhanced = draw(&backlit, true, 0.65, 0.0);
    assert!(super::tests::dark_pixels(&enhanced, &legacy) > 500, "thin leaves should transmit backlight");
    let center = 4 * (80 * 240 + 120);
    // A crown must not go dark where the camera passes from its sunlit half to the other.
    let sunlit = f32::from(draw(&sunlit, true, 0.65, 0.0)[center]);
    let share = f32::from(enhanced[center]) / sunlit;
    assert!((0.45..0.95).contains(&share), "the far side of a crown shows {share} of its sunlit side");
    // At full night the extra transmission fades beyond the scene's red multiplier (0.30).
    let night = draw(&backlit, true, 0.65, 1.0)[center];
    let day = enhanced[center];
    assert!(night > 0 && night < day / 6, "backlit foliage day {day}, night {night}");
    assert!(draw(&backlit, true, 0.65, 0.0) == enhanced);
}

/// A level 30 m card at the origin whose normals face `normal`.
fn card(r: &mut Renderer, shading: Shading, normal: Vec3) -> Instance {
    let mut card = MeshBuilder::new();
    card.state(None, BlendMode::Opaque, shading);
    let corners = [(-15.0, -15.0), (15.0, -15.0), (15.0, 15.0), (-15.0, 15.0)];
    card.flat_quad(corners.map(|(x, y)| Vec3::new(x, y, 0.0)), [128; 4]);
    let mut card = card.finish();
    for vertex in &mut card.vertices {
        vertex.normal = normal.to_array();
    }
    Instance::new(card.upload(r, "plant"), Mat4::IDENTITY)
}

fn daylight() -> SurfaceLight {
    SurfaceLight {
        ambient: [0.1; 3],
        ambient_alpha: 1.0,
        diffuse: [0.5; 3],
        specular: [0.0; 3],
        specular_power: 1.0,
        reflection_scale: 0.0,
        reflective_specular_scale: 1.0,
        shadow_strength: 1.0,
    }
}

const CENTRE: usize = 4 * (80 * 240 + 120);

#[test]
#[ignore = "requires a real GPU"]
fn hedges_match_ordinary_scenery_until_the_enhanced_skylight_lights_their_leaves() {
    let _serial = test_support::serial();
    let mut r = test_support::headless((240, 160)).expect("foliage GPU");
    let (mut frame, _, _) = super::tests::scene(&mut r);
    frame.surface_light = Some(daylight());
    let [wall, hedge] = [Shading::World, Shading::WorldFoliage].map(|shading| [card(&mut r, shading, frame.light_dir)]);
    let mut draw = |instances: &[Instance], world_skylight| {
        r.set_render_experiments(RenderExperiments {
            original_world_materials: true,
            world_skylight,
            world_skylight_strength: 0.65,
            ..Default::default()
        });
        r.capture(240, 160, &frame, instances).unwrap()
    };
    assert!(draw(&wall, false) == draw(&hedge, false), "without the enhancement a hedge is ordinary scenery");
    let (wall, hedge) = (draw(&wall, true)[CENTRE], draw(&hedge, true)[CENTRE]);
    assert!(u32::from(hedge) > 2 * u32::from(wall), "the shaded side of a hedge {hedge}, of a wall {wall}");
}

#[test]
#[ignore = "requires a real GPU"]
fn an_overcast_takes_the_extra_light_from_leaves_and_nothing_from_the_ground() {
    let _serial = test_support::serial();
    let mut r = test_support::headless((240, 160)).expect("foliage GPU");
    let (mut frame, _, _) = super::tests::scene(&mut r);
    frame.surface_light = Some(daylight());
    // The renderer keeps the state of a sky only when there is one.
    let white = TextureDesc { label: "sky", width: 1, height: 1, format: PixelFormat::Rgba8, mips: vec![&[255; 4]] };
    let texture = r.create_texture(&white);
    let sky = SkyMaterialDesc { kind: SkyLayerKind::Base, diffuse: texture, miscellaneous: texture };
    r.create_sky_material(&sky).expect("a sky");
    let [ground, tree] = [Shading::World, Shading::Tree].map(|shading| [card(&mut r, shading, frame.light_dir)]);
    let mut draw = |instances: &[Instance], world_skylight, leaf_shade| {
        r.set_render_experiments(RenderExperiments {
            original_world_materials: true,
            world_skylight,
            world_skylight_strength: 0.65,
            ..Default::default()
        });
        r.set_sky_state(SkyState { leaf_shade, ..Default::default() });
        r.capture(240, 160, &frame, instances).unwrap()
    };
    assert!(draw(&ground, true, 0.0) == draw(&ground, true, 1.0));
    assert!(draw(&tree, false, 0.0) == draw(&tree, false, 1.0), "the original's trees have no extra light to lose");
    let [open, half, full] = [0.0, 0.5, 1.0].map(|shade| u32::from(draw(&tree, true, shade)[CENTRE]));
    assert!(open > half + 10 && half > full + 10, "{open} {half} {full}");
}

#[test]
#[ignore = "requires a real GPU"]
fn a_plant_shades_its_own_leaves_less_than_other_things_do() {
    let _serial = test_support::serial();
    let mut r = test_support::headless((240, 160)).expect("foliage GPU");
    let (mut frame, _, _) = super::tests::scene(&mut r);
    frame.surface_light = Some(daylight());
    r.set_render_experiments(RenderExperiments {
        original_world_materials: true,
        world_skylight: true,
        world_skylight_strength: 0.65,
        sun_shadows: true,
        shadow_resolution: 1024,
        ..Default::default()
    });
    for (shading, inside) in [(Shading::Tree, 6.0), (Shading::WorldFoliage, 2.0)] {
        let leaves = [card(&mut r, shading, frame.light_dir)];
        let mut below = |distance: Option<f32>| {
            let blocker = distance.map(|distance| {
                let mut blocker = leaves[0];
                blocker.transform = Mat4::from_translation(-frame.light_dir * distance);
                blocker
            });
            r.set_shadow_casters(Some(blocker.as_slice()));
            r.capture(240, 160, &frame, &leaves).unwrap()[CENTRE]
        };
        let (open, own, other) = (below(None), below(Some(inside)), below(Some(25.0)));
        assert!(own > other + 10 && open > own + 10, "{shading:?}: open {open}, own shade {own}, other shade {other}");
    }
}

#[test]
#[ignore = "requires a real GPU"]
fn foliage_contact_plane_does_not_create_self_shadows_during_camera_motion() {
    let _serial = test_support::serial();
    let mut r = test_support::headless((240, 160)).expect("foliage GPU");
    let pixels: Vec<u8> = (0..16 * 16)
        .flat_map(|i| {
            [
                64,
                128,
                32,
                match i % 4 {
                    0 => 0,
                    _ => 255,
                },
            ]
        })
        .collect();
    let texture = r.create_texture(&TextureDesc {
        label: "leaf cutout",
        width: 16,
        height: 16,
        format: PixelFormat::Rgba8,
        mips: vec![&pixels],
    });
    let mut mesh = MeshBuilder::new();
    mesh.state(Some(texture), BlendMode::AlphaTest, Shading::Tree);
    mesh.flat_quad(
        [Vec3::new(-8.0, -8.0, -6.0), Vec3::new(8.0, -8.0, 6.0), Vec3::new(8.0, 8.0, 6.0), Vec3::new(-8.0, 8.0, -6.0)],
        [255; 4],
    );
    let mut mesh = mesh.finish();
    for vertex in &mut mesh.vertices {
        vertex.normal = Vec3::Z.to_array();
    }
    let mesh = mesh.upload(&mut r, "leaf card with authored lighting normals");
    let instances = [Instance::new(mesh, Mat4::IDENTITY)];
    for offset in [-0.03, 0.0, 0.03] {
        let eye = Vec3::new(-3.0 + offset, -10.0, 10.0);
        let frame = FrameParams {
            view: glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Z),
            projection: Projection::PerspectiveInfiniteReverse { fov_y: 1.0, aspect: 1.5, near: 0.1 },
            camera_position: eye,
            light_dir: -Vec3::new(0.8, 0.0, 0.6),
            clear_color: [0.0; 3],
            fog: None,
            scattering: None,
            surface_light: Some(SurfaceLight {
                ambient: [0.3; 3],
                ambient_alpha: 1.0,
                diffuse: [0.7; 3],
                specular: [0.0; 3],
                specular_power: 1.0,
                reflection_scale: 0.0,
                reflective_specular_scale: 1.0,
                shadow_strength: 1.0,
            }),
            camera_cut: false,

            shadow_tuning: None,
        };
        let settings = RenderExperiments {
            original_world_materials: true,
            lighting_debug: LightingDebug::SunVisibility,
            contact_length: 0.63,
            ..Default::default()
        };
        r.set_render_experiments(settings);
        let baseline = r.capture(240, 160, &frame, &instances).unwrap();
        r.set_render_experiments(RenderExperiments { contact_shadows: true, ..settings });
        let contact = r.capture(240, 160, &frame, &instances).unwrap();
        let visible: Vec<_> =
            baseline.as_chunks::<4>().0.iter().zip(contact.as_chunks::<4>().0).filter(|(a, _)| a[0] > 250).collect();
        assert!(visible.len() > 3000);
        let dark = visible.iter().filter(|(_, b)| b[0] < 245).count();
        assert!(dark * 100 < visible.len(), "false leaf contacts {dark}/{} at offset {offset}", visible.len());
        r.apply_graphics(&GraphicsSettings {
            ao: AoSettings { quality: AoQuality::High, intensity: 1.0, ..Default::default() },
            ..Default::default()
        });
        r.set_render_experiments(RenderExperiments { lighting_debug: LightingDebug::AmbientVisibility, ..settings });
        let ambient = r.capture(240, 160, &frame, &instances).unwrap();
        let visible: Vec<_> =
            baseline.as_chunks::<4>().0.iter().zip(ambient.as_chunks::<4>().0).filter(|(a, _)| a[0] > 250).collect();
        let dark = visible.iter().filter(|(_, b)| b[0] < 245).count();
        assert!(dark * 100 < visible.len(), "false leaf AO {dark}/{} at offset {offset}", visible.len());
        r.apply_graphics(&GraphicsSettings::default());
    }
}

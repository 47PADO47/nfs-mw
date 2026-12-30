//! Pixel fixtures measured independently with the original PC vertex/pixel shaders.
//! Synthetic inputs only; `docs/specs/world-material-routing.md` describes the contract.

use blackbox_gfx::{
    BlendMode, DrawRange, FrameParams, Instance, MeshDesc, PixelFormat, Projection, RenderBackend, RenderExperiments,
    RgbaImage, Scattering, Shading, SurfaceLight, TextureDesc, Vertex,
};
use glam::{Mat4, Vec3, Vec4};

use super::{Renderer, test_support};

const COLOR: [u8; 4] = [191, 128, 64, 102];

#[test]
#[ignore = "needs a GPU"]
fn directional_world_ambient_changes_diffuse_but_preserves_unlit_and_zero_strength() {
    let _gpu = test_support::serial();
    let mut renderer = renderer();
    let mut frame = frame();
    let light = frame.surface_light.as_mut().unwrap();
    light.ambient = [0.3; 3];
    light.ambient_alpha = 1.0;
    light.diffuse = [0.0; 3];
    let base = renderer.render_experiments();
    for shading in [Shading::World, Shading::Tree, Shading::WorldNoFog, Shading::WorldPrelit] {
        let before = capture(&mut renderer, &frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, 1.0]);
        renderer.set_render_experiments(RenderExperiments {
            world_skylight: true,
            world_skylight_strength: 0.0,
            ..base
        });
        let zero = capture(&mut renderer, &frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, 1.0]);
        assert_eq!(before.pixel(32, 32), zero.pixel(32, 32));
        renderer.set_render_experiments(RenderExperiments { world_skylight: true, ..base });
        let enhanced = capture(&mut renderer, &frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, 1.0]);
        if matches!(shading, Shading::WorldNoFog | Shading::WorldPrelit) {
            assert_eq!(before.pixel(32, 32), enhanced.pixel(32, 32), "unlit family");
        }
        if matches!(shading, Shading::World | Shading::Tree) {
            let down = capture(&mut renderer, &frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, -1.0]);
            assert_ne!(enhanced.pixel(32, 32), down.pixel(32, 32), "directional ambient");
            assert_ne!(before.pixel(32, 32), enhanced.pixel(32, 32));
        }
        renderer.set_render_experiments(base);
        let restored = capture(&mut renderer, &frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, 1.0]);
        assert_eq!(before.pixel(32, 32), restored.pixel(32, 32));
    }
}

mod grouped;

fn renderer() -> Renderer {
    let mut renderer = Renderer::headless((64, 64), test_support::options())
        .expect("the selected GPU API must be available for an original-material fixture");
    renderer.set_render_experiments(RenderExperiments { original_world_materials: true, ..Default::default() });
    renderer
}

fn frame() -> FrameParams {
    FrameParams {
        // Keep world-space z=1 for fog while projecting every quad vertex to clip z=0.5.
        view: Mat4::from_cols(Vec4::X, Vec4::Y, Vec4::new(0.0, 0.0, 0.5, 0.0), Vec4::W),
        projection: Projection::Identity,
        camera_position: Vec3::ZERO,
        light_dir: Vec3::NEG_Z,
        clear_color: [0.0; 3],
        fog: None,
        scattering: None,
        surface_light: Some(SurfaceLight {
            shadow_strength: 1.0,
            specular: [0.0; 3],
            specular_power: 1.0,
            reflection_scale: 0.0,
            reflective_specular_scale: 1.0,
            ambient: [0.2, 0.4, 0.6],
            ambient_alpha: 0.5,
            diffuse: [0.3, 0.2, 0.1],
        }),
        camera_cut: false,

        shadow_tuning: None,
    }
}

fn capture(
    renderer: &mut Renderer,
    frame: &FrameParams,
    shading: Shading,
    blend: BlendMode,
    color: [u8; 4],
    normal: [f32; 3],
) -> RgbaImage {
    capture_placed(renderer, frame, shading, blend, color, normal, Mat4::IDENTITY)
}

fn capture_placed(
    renderer: &mut Renderer,
    frame: &FrameParams,
    shading: Shading,
    blend: BlendMode,
    color: [u8; 4],
    normal: [f32; 3],
    transform: Mat4,
) -> RgbaImage {
    let vertices = [[-1.0, -1.0, 1.0], [-1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, -1.0, 1.0]].map(|position| Vertex {
        position,
        normal,
        color_bgra: color,
        uv: [0.5; 2],
    });
    let texture = renderer.create_texture(&TextureDesc {
        label: "synthetic original-material diffuse",
        width: 1,
        height: 1,
        format: PixelFormat::Rgba8,
        mips: vec![&[64, 128, 192, 128]],
    });
    let mesh = renderer.create_mesh(&MeshDesc {
        secondary_uvs: None,
        tangents: None,
        label: "synthetic original-material quad",
        vertices: &vertices,
        indices: &[0, 1, 2, 0, 2, 3],
        draws: vec![DrawRange {
            first_index: 0,
            index_count: 6,
            base_vertex: 0,
            texture: Some(texture),
            blend,
            shading,
            two_sided: true,
        }],
    });
    renderer.render(frame, &[Instance::new(mesh, transform)]).unwrap();
    let image = renderer.read_output().expect("headless output").unwrap();
    renderer.destroy_mesh(mesh);
    renderer.destroy_texture(texture);
    image
}

fn assert_rgb(image: &RgbaImage, at: (u32, u32), expected: [u8; 3], label: &str) {
    let actual = image.pixel(at.0, at.1).unwrap();
    for (channel, expected) in expected.into_iter().enumerate() {
        // Legacy PS 1.1 rounding and pixel-center conventions differ slightly between APIs.
        assert!(
            actual[channel].abs_diff(expected) <= 2,
            "{label} at {at:?}: {actual:?}, expected channel {channel}={expected}"
        );
    }
}

#[test]
#[ignore = "needs a GPU"]
fn world_marker_lights_faces_without_modulating_the_sun_by_the_pulse() {
    let _gpu = test_support::serial();
    let mut renderer = renderer();
    let frame = frame();
    // Independent World fixture below, with the marker's scale and its full pulse range.
    for scale in [0.18, 0.20, 0.22] {
        let mut read = |z| {
            let transform = Mat4::from_scale(Vec3::splat(scale));
            capture_placed(
                &mut renderer,
                &frame,
                Shading::WorldMarker,
                BlendMode::Opaque,
                COLOR,
                [0.0, 0.0, z],
                transform,
            )
        };
        assert_rgb(&read(1.0), (32, 32), [42, 77, 125], "sunlit");
        assert_rgb(&read(0.5), (32, 32), [22, 51, 105], "authored short normal");
        assert_rgb(&read(-1.0), (32, 32), [3, 26, 86], "ambient only");
    }
}

#[test]
#[ignore = "needs a GPU"]
fn original_world_light_uses_authored_ambient_alpha_and_source_normal_length() {
    let _gpu = test_support::serial();
    let mut renderer = renderer();
    let mut frame = frame();
    for shading in [Shading::World, Shading::Tree] {
        let image = capture(&mut renderer, &frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, 1.0]);
        assert_rgb(&image, (32, 32), [42, 77, 125], "independent baseline");
        frame.surface_light.as_mut().unwrap().ambient_alpha = 0.0;
        let image = capture(&mut renderer, &frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, 1.0]);
        assert_rgb(&image, (32, 32), [38, 51, 38], "ambient intensity zero");
        frame.surface_light.as_mut().unwrap().ambient_alpha = 1.0;
        let image = capture(&mut renderer, &frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, 1.0]);
        assert_rgb(&image, (32, 32), [45, 103, 211], "ambient intensity one");
        frame.surface_light.as_mut().unwrap().ambient_alpha = 0.5;
        let image = capture(&mut renderer, &frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, 0.5]);
        assert_rgb(&image, (32, 32), [22, 51, 105], "source normals are not renormalized");
    }
    frame.surface_light.as_mut().unwrap().diffuse = [4.0, 3.0, 2.0];
    let image = capture(&mut renderer, &frame, Shading::World, BlendMode::Opaque, COLOR, [0.0, 0.0, 1.0]);
    assert_rgb(&image, (32, 32), [131, 255, 255], "vertex COLOR saturation precedes texture multiplication");
}

#[test]
#[ignore = "needs a GPU"]
fn original_world_and_tree_fog_differ_and_are_interpolated_from_vertices() {
    let _gpu = test_support::serial();
    let mut renderer = renderer();
    let mut frame = frame();
    frame.scattering = Some(Scattering {
        rayleigh: [0.2, 0.3, 0.4],
        mie: [0.1, 0.2, 0.3],
        g: 0.1,
        to_sun: Vec3::Z,
        distance_scale: 0.75,
        in_scatter_scale: 1.0,
        fog: 0.0,
        bank: Default::default(),
    });
    for (shading, expected, center, right) in [
        (Shading::World, [46, 73, 84], [47, 71, 75], [47, 72, 79]),
        (Shading::Tree, [35, 61, 112], [32, 56, 109], [34, 59, 111]),
    ] {
        frame.camera_position = Vec3::ZERO;
        let image = capture(&mut renderer, &frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, 1.0]);
        assert_rgb(&image, (32, 32), expected, "family-specific extinction");
        frame.camera_position = Vec3::new(2.0, 0.0, 0.0);
        let image = capture(&mut renderer, &frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, 1.0]);
        assert_rgb(&image, (32, 32), center, "vertex fog center");
        assert_rgb(&image, (48, 32), right, "vertex interpolation differs from per-pixel fog");
    }
    for shading in [Shading::WorldNoFog, Shading::WorldPrelit] {
        let image = capture(&mut renderer, &frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, 1.0]);
        assert_rgb(&image, (32, 32), [32, 128, 255], "unlit no-fog families ignore atmosphere");
    }
}

#[test]
#[ignore = "needs a GPU"]
fn every_family_fades_into_the_same_grey_in_fog_and_added_light_just_goes() {
    let _gpu = test_support::serial();
    let mut renderer = renderer();
    let mut frame = frame();
    frame.clear_color = [0.72; 3];
    frame.scattering = Some(Scattering {
        rayleigh: [0.0; 3],
        mie: [20.0; 3],
        g: 0.0,
        to_sun: Vec3::Z,
        distance_scale: 1.0,
        in_scatter_scale: 0.72 * 4.0 * std::f32::consts::PI,
        fog: 1.0,
        bank: Default::default(),
    });
    for shading in [
        Shading::World,
        Shading::Tree,
        Shading::WorldDistant,
        Shading::WorldNoFog,
        Shading::WorldPrelit,
        Shading::PrelitDistant,
        Shading::Lit,
    ] {
        let image = capture(&mut renderer, &frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, 1.0]);
        assert_rgb(&image, (32, 32), [184; 3], &format!("{shading:?}"));
    }
    let glow = capture(&mut renderer, &frame, Shading::WorldNoFog, BlendMode::Additive, COLOR, [0.0, 0.0, 1.0]);
    let empty = capture(&mut renderer, &frame, Shading::WorldNoFog, BlendMode::Additive, [0; 4], [0.0, 0.0, 1.0]);
    assert_eq!(glow.pixel(32, 32), empty.pixel(32, 32), "added light behind the fog");
}

#[test]
#[ignore = "needs a GPU"]
fn original_alpha_distinguishes_tree_world_and_doubled_prelit() {
    let _gpu = test_support::serial();
    let mut renderer = renderer();
    let frame = frame();
    for (shading, expected) in [
        (Shading::World, [8, 15, 25]),
        (Shading::Tree, [21, 39, 63]),
        (Shading::WorldNoFog, [6, 26, 51]),
        (Shading::WorldPrelit, [13, 51, 102]),
    ] {
        let image = capture(&mut renderer, &frame, shading, BlendMode::AlphaBlend, COLOR, [0.0, 0.0, 1.0]);
        assert_rgb(&image, (32, 32), expected, "original alpha observable through blending");
    }
    let invisible_vertex = [COLOR[0], COLOR[1], COLOR[2], 0];
    for (shading, expected) in [(Shading::World, [0, 0, 0]), (Shading::Tree, [42, 77, 125])] {
        let image = capture(&mut renderer, &frame, shading, BlendMode::AlphaTest, invisible_vertex, [0.0, 0.0, 1.0]);
        assert_rgb(&image, (32, 32), expected, "tree cutout ignores vertex alpha");
    }
    let partial_vertex = [COLOR[0], COLOR[1], COLOR[2], 127];
    for (shading, expected) in [(Shading::WorldNoFog, [0, 0, 0]), (Shading::WorldPrelit, [32, 128, 255])] {
        let image = capture(&mut renderer, &frame, shading, BlendMode::AlphaTest, partial_vertex, [0.0, 0.0, 1.0]);
        assert_rgb(&image, (32, 32), expected, "doubled prelit alpha changes cutout coverage");
    }
}

#[test]
#[ignore = "needs a GPU"]
fn half_alpha_world_walls_survive_cutout_while_transparent_texels_still_disappear() {
    let _gpu = test_support::serial();
    let mut r = renderer();
    let mut graphics = *r.graphics();
    graphics.ao.quality = blackbox_gfx::AoQuality::High;
    r.apply_graphics(&graphics);
    let mut view = frame();
    let eye = Vec3::new(0.0, -3.0, 3.0);
    view.view = glam::camera::rh::view::look_at_mat4(eye, Vec3::Z, Vec3::Z);
    view.projection = Projection::PerspectiveInfiniteReverse { fov_y: 0.9, aspect: 1.0, near: 0.1 };
    view.camera_position = eye;
    view.camera_cut = true;
    for original_world_materials in [false, true] {
        r.set_render_experiments(RenderExperiments { original_world_materials, ..Default::default() });
        let color = [COLOR[0], COLOR[1], COLOR[2], 253];
        // The fixture's 128/255 texel times 253/255 is approximately the installed wall's 127/255.
        let opaque = capture(&mut r, &view, Shading::World, BlendMode::Opaque, color, [0.0, 0.0, 1.0]);
        let cutout = capture(&mut r, &view, Shading::World, BlendMode::AlphaTest, color, [0.0, 0.0, 1.0]);
        assert_eq!(opaque.pixel(32, 32), cutout.pixel(32, 32), "solid coverage must survive authored half alpha");
        let normals = &r.surfaces.as_ref().expect("surface prepass").targets.normals;
        let pixels = r.read_raw_texture(normals.texture(), (64, 64), 8).unwrap();
        let at = (32 * 64 + 32) * 8;
        assert_eq!(&pixels[at + 6..at + 8], &[0, 60], "the normal prepass retains the visible wall too");
        let empty = capture(
            &mut r,
            &view,
            Shading::World,
            BlendMode::AlphaTest,
            [COLOR[0], COLOR[1], COLOR[2], 0],
            [0.0, 0.0, 1.0],
        );
        assert_eq!(empty.pixel(32, 32).unwrap()[..3], [0; 3], "transparent coverage stays empty");
    }
}

#[test]
#[ignore = "needs a GPU"]
fn night_dims_opaque_unlit_surfaces_but_preserves_blended_artwork() {
    let _gpu = test_support::serial();
    let mut renderer = renderer();
    let frame = frame();
    let day = renderer.render_experiments();
    for shading in [Shading::WorldNoFog, Shading::WorldPrelit] {
        let before = capture(&mut renderer, &frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, 1.0]);
        let blended = capture(&mut renderer, &frame, shading, BlendMode::Additive, COLOR, [0.0, 0.0, 1.0]);
        renderer.set_render_experiments(RenderExperiments { experimental_night: true, ..day });
        let night = capture(&mut renderer, &frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, 1.0]);
        let night_blended = capture(&mut renderer, &frame, shading, BlendMode::Additive, COLOR, [0.0, 0.0, 1.0]);
        assert!(night.pixel(32, 32).unwrap()[0] < before.pixel(32, 32).unwrap()[0]);
        assert_eq!(blended.pixel(32, 32), night_blended.pixel(32, 32));
        renderer.set_render_experiments(day);
        assert_eq!(
            before.pixel(32, 32),
            capture(&mut renderer, &frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, 1.0]).pixel(32, 32)
        );
    }
}

#[test]
#[ignore = "needs a GPU"]
fn distant_scenery_matches_daylight_but_dims_more_at_night() {
    let _gpu = test_support::serial();
    let mut renderer = renderer();
    let mut frame = frame();
    frame.camera_position = Vec3::new(0.0, 0.0, -300.0);
    let read = |renderer: &mut Renderer, shading| {
        capture(renderer, &frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, 1.0]).pixel(32, 32).unwrap()
    };
    renderer.set_night_blend(Some(0.0));
    assert_eq!(read(&mut renderer, Shading::World), read(&mut renderer, Shading::WorldDistant));
    renderer.set_night_blend(Some(1.0));
    let nearby = read(&mut renderer, Shading::World);
    let distant = read(&mut renderer, Shading::WorldDistant);
    assert!(distant[0] < nearby[0] && distant[1] < nearby[1] && distant[2] < nearby[2]);
    renderer.set_night_blend(Some(0.0));
    assert_eq!(read(&mut renderer, Shading::World), read(&mut renderer, Shading::WorldDistant));
}

#[test]
#[ignore = "needs a GPU"]
fn distant_prelit_buildings_keep_day_and_near_lighting() {
    let _gpu = test_support::serial();
    let mut renderer = renderer();
    let mut near = frame();
    let read = |renderer: &mut Renderer, frame: &FrameParams, shading| {
        capture(renderer, frame, shading, BlendMode::Opaque, COLOR, [0.0, 0.0, 1.0]).pixel(32, 32).unwrap()
    };
    renderer.set_night_blend(Some(1.0));
    assert_eq!(read(&mut renderer, &near, Shading::Prelit), read(&mut renderer, &near, Shading::PrelitDistant));
    near.camera_position = Vec3::new(0.0, 0.0, -300.0);
    let ordinary = read(&mut renderer, &near, Shading::Prelit);
    let distant = read(&mut renderer, &near, Shading::PrelitDistant);
    assert!(distant[0] < ordinary[0] && distant[1] < ordinary[1] && distant[2] < ordinary[2]);
    renderer.set_night_blend(Some(0.0));
    assert_eq!(read(&mut renderer, &near, Shading::Prelit), read(&mut renderer, &near, Shading::PrelitDistant));
}

#[test]
#[ignore = "needs a GPU"]
fn masked_emissive_material_follows_instance_power() {
    let [off, on] = emissive(BlendMode::Opaque);
    assert!(on[0] > off[0] + 10, "off={off:?} on={on:?}");
}

#[test]
#[ignore = "needs a GPU"]
fn a_card_of_added_light_is_gone_without_power() {
    let [off, on] = emissive(BlendMode::Additive);
    let mut empty = renderer();
    empty.render(&frame(), &[]).unwrap();
    assert_eq!(off, empty.read_output().unwrap().unwrap().pixel(32, 32).unwrap());
    assert!(on[0] > off[0] + 10, "off={off:?} on={on:?}");
}

/// The middle pixel of a grey emissive square, without power and with it.
fn emissive(blend: BlendMode) -> [[u8; 4]; 2] {
    let _gpu = test_support::serial();
    let mut r = renderer();
    let vertices = [[-1.0, -1.0, 1.0], [-1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, -1.0, 1.0]].map(|position| Vertex {
        position,
        normal: [0.0, 0.0, 1.0],
        color_bgra: [128, 128, 128, 255],
        uv: [0.5; 2],
    });
    let texture = r.create_texture(&TextureDesc {
        label: "emissive test",
        width: 1,
        height: 1,
        format: PixelFormat::Rgba8,
        mips: vec![&[128, 128, 128, 255]],
    });
    let mesh = r.create_mesh(&MeshDesc {
        label: "emissive test",
        vertices: &vertices,
        tangents: None,
        secondary_uvs: None,
        indices: &[0, 1, 2, 0, 2, 3],
        draws: vec![DrawRange {
            first_index: 0,
            index_count: 6,
            base_vertex: 0,
            texture: Some(texture),
            blend,
            shading: Shading::WorldEmissive,
            two_sided: true,
        }],
    });
    let mut instance = Instance::new(mesh, Mat4::IDENTITY);
    [0.0, 1.0].map(|power| {
        instance.emission = power;
        r.render(&frame(), &[instance]).unwrap();
        r.read_output().unwrap().unwrap().pixel(32, 32).unwrap()
    })
}

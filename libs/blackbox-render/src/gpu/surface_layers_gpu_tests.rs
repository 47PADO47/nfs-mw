//! Draws a flat surface with a variation map and decals.
use super::{array, chain_bytes};
use crate::gpu::test_support;
use blackbox_gfx::{
    BlendMode, DrawRange, FrameParams, Instance, LAYER_PICTURE_SIZE, MeshDesc, PixelFormat, Projection, RenderBackend,
    RenderExperiments, Shading, SurfaceDecal, SurfaceLayers, TextureDesc, TextureVariation, VARIATION_MAP_SIZE,
    VariationTone, Vertex,
};
use glam::{Mat4, Vec3, Vec4};

/// One opaque red BC3 block after another.
fn red() -> Vec<u8> {
    [255, 255, 0, 0, 0, 0, 0, 0, 0x00, 0xF8, 0, 0, 0, 0, 0, 0].repeat(chain_bytes(LAYER_PICTURE_SIZE, 4, 16) / 16)
}

fn decal(x: f32, normal: [f32; 3], stain: bool) -> SurfaceDecal {
    SurfaceDecal {
        picture: 0,
        relief: None,
        stain,
        centre: [x, 0.0, 1.1],
        normal,
        right: [1.0, 0.0, 0.0],
        up: [0.0, 1.0, 0.0],
        size: [0.4, 0.4],
        opacity: 1.0,
        tint: [1.0; 3],
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_map_evens_the_picture_out_and_decals_lie_where_they_are_placed() {
    let _gpu = test_support::serial();
    let Some(mut renderer) = test_support::headless((64, 64)) else { return };
    let base = RenderExperiments { surface_wear: 0.0, original_world_materials: true, ..Default::default() };
    renderer.set_render_experiments(base);
    // A gain of one stop everywhere, and no region.
    let maps = vec![[191, 191, 191, 0].repeat(chain_bytes(VARIATION_MAP_SIZE, 1, 4) / 4)];
    let toward = [0.0, 0.0, -1.0];
    let decals = vec![decal(-0.6, toward, false), decal(0.0, toward, true), decal(0.6, [0.0, 0.0, 1.0], false)];
    renderer.set_surface_layers(&SurfaceLayers { maps, pictures: vec![red()], decals });

    let texture = renderer.create_texture(&TextureDesc {
        label: "plain wall",
        width: 1,
        height: 1,
        format: PixelFormat::Rgba8,
        mips: vec![&[64, 100, 120, 255]],
    });
    renderer.set_texture_variation(
        texture,
        TextureVariation { map: 1, decals: true, tone: VariationTone::Built, ..Default::default() },
    );
    let vertices = [[-1.0, -1.0, 1.0], [-1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, -1.0, 1.0]].map(|position| Vertex {
        position,
        normal: [0.0, 0.0, -1.0],
        color_bgra: [128, 128, 128, 255],
        uv: [0.5 * position[0], 0.5 * position[1]],
    });
    let mesh = renderer.create_mesh(&MeshDesc {
        secondary_uvs: None,
        tangents: None,
        label: "wall",
        vertices: &vertices,
        indices: &[0, 1, 2, 0, 2, 3],
        draws: vec![DrawRange {
            first_index: 0,
            index_count: 6,
            base_vertex: 0,
            texture: Some(texture),
            blend: BlendMode::Opaque,
            shading: Shading::WorldNoFog,
            two_sided: true,
        }],
    });
    let frame = FrameParams {
        view: Mat4::from_cols(Vec4::X, Vec4::Y, Vec4::new(0.0, 0.0, 0.5, 0.0), Vec4::W),
        projection: Projection::Identity,
        camera_position: Vec3::ZERO,
        light_dir: Vec3::NEG_Z,
        clear_color: [0.0; 3],
        fog: None,
        scattering: None,
        surface_light: None,
        camera_cut: false,
        shadow_tuning: None,
    };
    let mut shoot = |options: RenderExperiments| {
        renderer.set_render_experiments(options);
        renderer.render(&frame, &[Instance::new(mesh, Mat4::IDENTITY)]).unwrap();
        let image = renderer.read_output().expect("headless output").unwrap();
        // The paint decal, the stain, the one that faces away and the bare wall below them.
        [13, 32, 51]
            .map(|x| image.pixel(x, 32).unwrap()[..3].to_vec())
            .into_iter()
            .chain([image.pixel(32, 60).unwrap()[..3].to_vec()])
            .collect::<Vec<_>>()
    };
    let off = shoot(RenderExperiments { surface_variation: false, surface_decals: false, ..base });
    assert!(off.iter().all(|c| c == &off[3]), "{off:?}");
    let on = shoot(base);
    let gain = f32::from(on[3][1]) / f32::from(off[3][1]);
    assert!((gain - 2f32.powf(1.0 / 2.2)).abs() < 0.05, "one stop in linear light: {gain}");
    assert!(on[0][0] > 100 && on[0][1] < 20 && on[0][2] < 20, "paint covers: {on:?}");
    assert!(on[1][0] == on[3][0] && on[1][1] < 20, "a stain keeps the wall's own red: {on:?}");
    assert_eq!(on[2], on[3], "a decal on the far side does not show");
    let bare = shoot(RenderExperiments { surface_decals: false, ..base });
    assert!(bare.iter().all(|c| c == &on[3]), "{bare:?}");
    // Wear must leave the map active at zero, change a lit surface and stay bounded at double strength.
    let worn = shoot(RenderExperiments { surface_decals: false, surface_wear: 2.0, ..base });
    let differences: Vec<_> = worn.iter().flatten().zip(bare.iter().flatten()).map(|(a, b)| a.abs_diff(*b)).collect();
    assert!(differences.iter().any(|d| *d > 0), "{worn:?}");
    assert!(differences.iter().all(|d| *d <= 28), "{worn:?}");
}

#[test]
#[ignore = "needs a GPU"]
fn pictures_of_the_wrong_size_leave_the_surface_alone() {
    let _gpu = test_support::serial();
    let Some(mut renderer) = test_support::headless((8, 8)) else { return };
    renderer.set_surface_layers(&SurfaceLayers { maps: vec![vec![0; 3]], pictures: vec![Vec::new()], decals: vec![] });
    assert_eq!(array(&renderer.device, "", (4, 2, 1), wgpu::TextureFormat::Rgba8Unorm).depth_or_array_layers(), 2);
}

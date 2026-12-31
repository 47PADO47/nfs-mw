//! Draws a level and an upright concrete surface in the rain.
use crate::gpu::{Renderer, test_support};
use blackbox_gfx::{
    BlendMode, DrawRange, FogShelter, FrameParams, Instance, MeshDesc, MeshHandle, PixelFormat, Projection, RainFinish,
    RenderBackend, RenderExperiments, Shading, SurfaceWater, TextureDesc, TextureVariation, Vertex,
};
use glam::{Mat4, Vec3};

const SIZE: u32 = 64;

/// A 40 m square that faces `normal`, with a finish of its own.
fn square(r: &mut Renderer, normal: Vec3, rain: RainFinish) -> MeshHandle {
    let texture = r.create_texture(&TextureDesc {
        label: "plain scenery",
        width: 1,
        height: 1,
        format: PixelFormat::Rgba8,
        mips: vec![&[150, 120, 90, 255]],
    });
    r.set_texture_variation(texture, TextureVariation { rain, ..Default::default() });
    let across = normal.any_orthonormal_vector();
    let along = normal.cross(across);
    let vertices = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|[x, y]| Vertex {
        position: ((across * x + along * y) * 20.0).to_array(),
        normal: normal.to_array(),
        color_bgra: [128, 128, 128, 255],
        uv: [0.0; 2],
    });
    r.create_mesh(&MeshDesc {
        secondary_uvs: None,
        tangents: None,
        label: "scenery",
        vertices: &vertices,
        indices: &[0, 1, 2, 0, 2, 3],
        draws: vec![DrawRange {
            first_index: 0,
            index_count: 6,
            base_vertex: 0,
            texture: Some(texture),
            blend: BlendMode::Opaque,
            shading: Shading::World,
            two_sided: true,
        }],
    })
}

/// The whole picture, seen from straight in front of the surface.
fn shoot(r: &mut Renderer, mesh: MeshHandle, normal: Vec3, enhanced: bool, dampness: f32) -> Vec<[u8; 3]> {
    shoot_in(r, mesh, normal, enhanced, [dampness, 0.0])
}

fn shoot_in(
    r: &mut Renderer,
    mesh: MeshHandle,
    normal: Vec3,
    enhanced: bool,
    [dampness, drying]: [f32; 2],
) -> Vec<[u8; 3]> {
    r.set_render_experiments(RenderExperiments {
        original_world_materials: true,
        enhanced_wet_surfaces: enhanced,
        ..Default::default()
    });
    r.set_surface_water(SurfaceWater { dampness, drying, ..Default::default() });
    let eye = normal * 10.0;
    let frame = FrameParams {
        view: glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, normal.any_orthonormal_vector()),
        projection: Projection::PerspectiveInfiniteReverse { fov_y: 0.9, aspect: 1.0, near: 0.1 },
        camera_position: eye,
        light_dir: -normal,
        clear_color: [0.1; 3],
        fog: None,
        scattering: None,
        surface_light: None,
        camera_cut: true,
        shadow_tuning: None,
    };
    r.render(&frame, &[Instance::new(mesh, Mat4::IDENTITY)]).unwrap();
    let image = r.read_output().expect("headless output").unwrap();
    let pixels = (0..SIZE).flat_map(|y| (0..SIZE).map(move |x| (x, y)));
    pixels.map(|(x, y)| image.pixel(x, y).unwrap()[..3].try_into().unwrap()).collect()
}

fn mean(picture: &[[u8; 3]]) -> f32 {
    picture.iter().flatten().map(|v| f32::from(*v)).sum::<f32>() / (3 * picture.len()) as f32
}

#[test]
#[ignore = "needs a GPU"]
fn rain_darkens_scenery_by_its_finish_and_slope_and_not_in_the_original_look() {
    let _gpu = test_support::serial();
    let Some(mut r) = test_support::headless((SIZE, SIZE)) else { return };
    let mut wet_share = |normal: Vec3, rain: RainFinish| {
        let mesh = square(&mut r, normal, rain);
        let dry = shoot(&mut r, mesh, normal, true, 0.0);
        assert!(mean(&dry) > 60.0, "the surface is lit");
        assert_eq!(dry, shoot(&mut r, mesh, normal, false, 0.0), "dry weather draws the same in both looks");
        assert_eq!(dry, shoot(&mut r, mesh, normal, false, 1.0), "the original look keeps scenery dry");
        mean(&shoot(&mut r, mesh, normal, true, 1.0)) / mean(&dry)
    };
    let concrete = wet_share(Vec3::Z, RainFinish::Porous);
    let wall = wet_share(Vec3::X, RainFinish::Porous);
    let metal = wet_share(Vec3::Z, RainFinish::Hard);
    let plant = wet_share(Vec3::Z, RainFinish::Plant);
    assert!((0.6..0.85).contains(&concrete), "concrete {concrete}");
    assert!(concrete < wall && wall < 0.97, "a wall gets less than the ground: {wall}");
    assert!(concrete < plant && plant < metal, "plant {plant}, metal {metal}");
    assert_eq!(wet_share(Vec3::NEG_Z, RainFinish::Porous), 1.0, "no rain from below");
    assert_eq!(wet_share(Vec3::Z, RainFinish::Never), 1.0);
}

/// How far apart the darkest and the lightest tenth of a picture are.
fn contrast(picture: &[[u8; 3]]) -> f32 {
    let mut green: Vec<u8> = picture.iter().map(|p| p[1]).collect();
    green.sort_unstable();
    let tenth = green.len() / 10;
    f32::from(green[green.len() - tenth]) - f32::from(green[tenth])
}

#[test]
#[ignore = "needs a GPU"]
fn walls_darken_evenly_and_level_ground_dries_in_patches() {
    let _gpu = test_support::serial();
    let Some(mut r) = test_support::headless((SIZE, SIZE)) else { return };
    let wall = square(&mut r, Vec3::X, RainFinish::Porous);
    let ground = square(&mut r, Vec3::Z, RainFinish::Porous);
    let plain = contrast(&shoot(&mut r, wall, Vec3::X, true, 0.0));
    let wet = contrast(&shoot(&mut r, wall, Vec3::X, true, 1.0));
    assert!(wet <= plain + 2.0, "a wet wall has no tracks or patches: {wet}, dry {plain}");
    let soaked = contrast(&shoot(&mut r, ground, Vec3::Z, true, 1.0));
    let drying = contrast(&shoot_in(&mut r, ground, Vec3::Z, true, [1.0, 1.0]));
    assert!(drying > soaked + 10.0, "drying {drying}, soaked {soaked}");
}

#[test]
#[ignore = "needs a GPU"]
fn scenery_under_a_roof_stays_dry_and_above_it_gets_wet() {
    let _gpu = test_support::serial();
    let Some(mut r) = test_support::headless((SIZE, SIZE)) else { return };
    let mesh = square(&mut r, Vec3::Z, RainFinish::Porous);
    let roof = |ceiling, [x0, y0, x1, y1]: [f32; 4]| FogShelter {
        bounds: [x0, y0, x1, y1],
        ceiling,
        polygon: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
    };
    let dry = shoot(&mut r, mesh, Vec3::Z, true, 0.0);
    let wet = shoot(&mut r, mesh, Vec3::Z, true, 1.0);
    r.set_rain_roofs(vec![roof(6.0, [-15.0, -15.0, 15.0, 15.0])]);
    assert_eq!(dry, shoot(&mut r, mesh, Vec3::Z, true, 1.0), "under the roof");
    r.set_rain_roofs(vec![roof(-3.0, [-15.0, -15.0, 15.0, 15.0])]);
    assert_eq!(wet, shoot(&mut r, mesh, Vec3::Z, true, 1.0), "on top of the roof");
    r.set_rain_roofs(vec![roof(6.0, [0.0, -30.0, 30.0, 30.0])]);
    let half = mean(&shoot(&mut r, mesh, Vec3::Z, true, 1.0));
    assert!(half > mean(&wet) + 3.0 && half < mean(&dry) - 3.0, "half under it");
}

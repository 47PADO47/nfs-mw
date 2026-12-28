//! Rays spent on shadow edges only, and receivers beside another surface's outline.
use crate::{Renderer, gpu::test_support};
use blackbox_gfx::*;
use blackbox_gfx_testkit::mesh::{MeshBuilder, prelit};
use glam::{Mat4, Vec3};

const SIZE: (u32, u32) = (320, 240);

fn enabled() -> bool {
    std::env::var("BLACKBOX_RT_REFLECTIONS").as_deref() == Ok("1") && test_support::test_api() == crate::Backend::Vulkan
}
fn quad(r: &mut Renderer, label: &str, corners: [Vec3; 4]) -> Instance {
    let mut mesh = MeshBuilder::new();
    mesh.state(None, BlendMode::Opaque, Shading::Prelit);
    mesh.flat_quad(corners, prelit([0.6; 3], 1.0));
    Instance::new(mesh.finish().upload(r, label), Mat4::IDENTITY)
}
fn frame(eye: Vec3, target: Vec3, light_dir: Vec3) -> FrameParams {
    FrameParams {
        view: glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Z),
        projection: Projection::PerspectiveInfiniteReverse { fov_y: 0.9, aspect: 320.0 / 240.0, near: 0.1 },
        camera_position: eye,
        light_dir,
        clear_color: [0.0; 3],
        fog: None,
        scattering: None,
        surface_light: None,
        camera_cut: false,
        shadow_tuning: None,
    }
}
fn soft() -> RenderExperiments {
    RenderExperiments {
        sun_shadows: true,
        ray_sun_shadows: true,
        ray_soft_shadows: true,
        ray_shadow_filter: 0.75,
        ray_shadow_resolution: 100,
        ray_shadow_adaptive: false,
        ray_shadow_samples: 16,
        sun_angle: 1.0,
        ..Default::default()
    }
}
/// Visibility and coverage of every pixel.
fn mask(r: &mut Renderer, options: RenderExperiments, frame: &FrameParams, scene: &[Instance]) -> Vec<[u8; 2]> {
    r.set_render_experiments(options);
    r.capture(SIZE.0, SIZE.1, frame, scene).unwrap();
    let mask = r.ray_shadows.as_ref().unwrap().mask.texture();
    r.read_raw_texture(mask, SIZE, 2).unwrap().as_chunks::<2>().0.to_vec()
}

#[test]
#[ignore = "requires Vulkan RT and BLACKBOX_RT_REFLECTIONS=1"]
fn a_wall_is_lit_up_to_its_own_edge() {
    if !enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).unwrap();
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    // A wall whose slanting lower edge hangs in front of another one. Nothing shades the front wall.
    let wall =
        quad(&mut r, "wall", [at(-20.0, 15.0, -3.0), at(20.0, 15.0, 4.0), at(20.0, 15.0, 30.0), at(-20.0, 15.0, 30.0)]);
    let recess = quad(
        &mut r,
        "recess",
        [at(-40.0, 17.0, -30.0), at(40.0, 17.0, -30.0), at(40.0, 17.0, 30.0), at(-40.0, 17.0, 30.0)],
    );
    r.set_shadow_casters(Some(&[wall]));
    let on_wall = |index: usize| {
        let pixel = glam::Vec2::new((index % 320) as f32 + 0.5, (index / 320) as f32 + 0.5);
        let half = (0.45f32).tan();
        let x = (pixel.x / 160.0 - 1.0) * half * (320.0 / 240.0) * 15.0;
        let z = (1.0 - pixel.y / 120.0) * half * 15.0;
        z > 0.5 + x * 0.175
    };
    for light in [Vec3::new(0.3, 0.8, -0.5), Vec3::new(-0.6, 0.5, -0.6), Vec3::new(0.8, 0.3, -0.4)] {
        let frame = frame(Vec3::ZERO, Vec3::Y, light.normalize());
        for (resolution, adaptive) in [(50, false), (100, false), (100, true)] {
            let options =
                RenderExperiments { ray_shadow_resolution: resolution, ray_shadow_adaptive: adaptive, ..soft() };
            let mask = mask(&mut r, options, &frame, &[wall, recess]);
            let dark = mask.iter().enumerate().filter(|(i, p)| on_wall(*i) && p[1] > 0 && p[0] < 250).count();
            assert_eq!(dark, 0, "sun {light}, {resolution} %, adaptive {adaptive}");
        }
    }
}

#[test]
#[ignore = "requires Vulkan RT and BLACKBOX_RT_REFLECTIONS=1"]
fn edge_rays_match_full_resolution_rays() {
    if !enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).unwrap();
    let plate = |r: &mut Renderer, label: &str, half: f32, z: f32| {
        let at = |x: f32, y: f32| Vec3::new(x * half, y * half, z);
        quad(r, label, [at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)])
    };
    let ground = plate(&mut r, "ground", 30.0, 0.0);
    let roof = plate(&mut r, "roof", 2.0, 20.0);
    r.set_shadow_casters(Some(&[roof]));
    let frame = frame(Vec3::new(0.0, -9.0, 2.0), Vec3::ZERO, Vec3::NEG_Z);
    let full = mask(&mut r, soft(), &frame, &[ground]);
    let edges = mask(&mut r, RenderExperiments { ray_shadow_adaptive: true, ..soft() }, &frame, &[ground]);
    let (mut worst, mut penumbra) = (0, 0);
    for (a, b) in full.iter().zip(&edges) {
        assert_eq!(a[1], b[1], "coverage does not depend on the rays");
        worst = worst.max(a[0].abs_diff(b[0]));
        penumbra += usize::from(a[0] > 2 && a[0] < 253);
    }
    assert!(penumbra > 200, "the scene has a soft edge: {penumbra}");
    // One of the eight rays is worth 32 steps.
    assert!(worst < 32, "an edge the scout missed: {worst}");
}

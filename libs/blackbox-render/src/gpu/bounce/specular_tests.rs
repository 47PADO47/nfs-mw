//! Multi-bounce specular paths: glossy/chrome car bodies, architectural windows and wet asphalt chain reflections
//! up to `diffuse_bounces` surfaces (2 or 3) when path tracing is active.
use crate::{Renderer, gpu::test_support};
use blackbox_gfx::*;
use blackbox_gfx_testkit::mesh::{MeshBuilder, prelit};
use glam::{Mat4, Vec3};

const SIZE: (u32, u32) = (256, 192);

fn vulkan_rt_enabled() -> bool {
    std::env::var("BLACKBOX_RT_REFLECTIONS").as_deref() == Ok("1") && test_support::api_has_rays()
}

fn quad(r: &mut Renderer, corners: [Vec3; 4], colour: [f32; 3], shading: Shading, label: &str) -> Instance {
    let mut mesh = MeshBuilder::new();
    mesh.state(None, BlendMode::Opaque, shading);
    mesh.flat_quad(corners, prelit(colour, 1.0));
    Instance::new(mesh.finish().upload(r, label), Mat4::IDENTITY)
}

fn centre_rgb(image: &RgbaImage) -> Vec3 {
    let (cx, cy) = (image.width / 2, image.height / 2);
    let mut sum = Vec3::ZERO;
    let mut count = 0.0;
    for y in cy - 8..=cy + 8 {
        for x in cx - 8..=cx + 8 {
            let p = image.pixel(x, y).expect("centre pixel");
            sum += Vec3::new(f32::from(p[0]), f32::from(p[1]), f32::from(p[2]));
            count += 1.0;
        }
    }
    sum / count
}

fn frame() -> FrameParams {
    let eye = Vec3::new(0.0, -6.0, 4.0);
    FrameParams {
        view: glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Z),
        projection: Projection::PerspectiveInfiniteReverse {
            fov_y: 0.6,
            aspect: SIZE.0 as f32 / SIZE.1 as f32,
            near: 0.1,
        },
        camera_position: eye,
        light_dir: Vec3::NEG_Z,
        clear_color: [0.0; 3],
        fog: None,
        scattering: None,
        surface_light: None,
        camera_cut: false,
        shadow_tuning: None,
    }
}

#[test]
#[ignore = "requires hardware ray queries and BLACKBOX_RT_REFLECTIONS=1"]
fn specular_paths_chain_two_and_three_bounces_across_chrome_and_windows() {
    if !vulkan_rt_enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("hardware RT renderer");
    let black = [0, 0, 0, 255];
    r.set_environment(Environment::Faces { size: 1, faces: [&black; 6] });

    let chrome_mat = r.create_glossy_material(&GlossyMaterial {
        model: GlossyModel::Custom,
        surface: Some(GlossySurface { kind: SurfaceKind::Conductor, roughness: 0.03, coat: 0.0 }),
        diffuse_min: [1.0, 1.0, 1.0, 1.0],
        diffuse_range: [0.0; 4],
        specular_min: [0.0; 3],
        specular_range: [0.0; 3],
        envmap_min: 2.0,
        envmap_range: 0.0,
        ..Default::default()
    });
    // Mirror A (floor z=0): camera (0,-6,4) -> (0,0,0) reflects along (0, 6, 4) to (0, 6, 4).
    let mirror_a = quad(
        &mut r,
        [
            Vec3::new(-16.0, -16.0, 0.0),
            Vec3::new(16.0, -16.0, 0.0),
            Vec3::new(16.0, 16.0, 0.0),
            Vec3::new(-16.0, 16.0, 0.0),
        ],
        [1.0; 3],
        Shading::Glossy(chrome_mat),
        "specular mirror A",
    );
    // Mirror B (vertical wall at y=6, normal -Y): reflects (0, 6, 4) -> (0, -6, 4) to (0, -10, 14.67).
    // Even simpler: bounce 1 hits (0, 6, 4), reflects to (0, -6, 12) (dir (0, -6, +4)).
    let mirror_b = quad(
        &mut r,
        [Vec3::new(-8.0, 6.0, 0.0), Vec3::new(8.0, 6.0, 0.0), Vec3::new(8.0, 6.0, 10.0), Vec3::new(-8.0, 6.0, 10.0)],
        [1.0; 3],
        Shading::Glossy(chrome_mat),
        "specular mirror B",
    );
    // Target wall at y=-6, z=8..16 (well above the camera at z=4!): hit by bounce 1 from mirror B at (0, -6, 12).
    let cyan_wall = quad(
        &mut r,
        [
            Vec3::new(-10.0, -6.0, 8.0),
            Vec3::new(-10.0, -6.0, 16.0),
            Vec3::new(10.0, -6.0, 16.0),
            Vec3::new(10.0, -6.0, 8.0),
        ],
        [0.0, 0.9, 1.0],
        Shading::Prelit,
        "bounce 2 cyan wall",
    );
    // Mirror C in place of `cyan_wall` at y=-6, z=8..16 (normal +Y): reflects (0, -6, +4) to (0, +6, +4) -> hits (0, 6, 20).
    let mirror_c = quad(
        &mut r,
        [
            Vec3::new(-10.0, -6.0, 8.0),
            Vec3::new(-10.0, -6.0, 16.0),
            Vec3::new(10.0, -6.0, 16.0),
            Vec3::new(10.0, -6.0, 8.0),
        ],
        [1.0; 3],
        Shading::Glossy(chrome_mat),
        "specular mirror C",
    );
    // Yellow wall at y=6, z=15..25: hit by bounce 2 from mirror C at (0, 6, 20).
    let yellow_wall = quad(
        &mut r,
        [
            Vec3::new(-12.0, 6.0, 15.0),
            Vec3::new(12.0, 6.0, 15.0),
            Vec3::new(12.0, 6.0, 25.0),
            Vec3::new(-12.0, 6.0, 25.0),
        ],
        [1.0, 0.9, 0.0],
        Shading::Prelit,
        "bounce 3 yellow wall",
    );

    let f = frame();
    let base = RenderExperiments {
        ray_car_reflections: true,
        paint_response: true,
        bounce_light: true,
        diffuse_cache: false,
        ..Default::default()
    };

    // 1. Two-bounce chrome chain: A -> B -> cyan wall.
    r.set_render_experiments(RenderExperiments { diffuse_bounces: 1, ..base });
    r.render(&f, &[mirror_a, mirror_b, cyan_wall]).unwrap();
    let one_bounce = centre_rgb(&r.read_output().unwrap().unwrap());
    r.set_render_experiments(RenderExperiments { diffuse_bounces: 2, ..base });
    r.render(&f, &[mirror_a, mirror_b, cyan_wall]).unwrap();
    let two_bounce = centre_rgb(&r.read_output().unwrap().unwrap());
    assert!(
        one_bounce.z < 5.0 && two_bounce.z > 60.0 && two_bounce.z > two_bounce.x + 40.0,
        "second specular bounce must reflect the cyan wall through mirror B: b1={one_bounce}, b2={two_bounce}"
    );

    // 2. Three-bounce chrome chain: A -> B -> C -> yellow wall.
    r.set_render_experiments(RenderExperiments { diffuse_bounces: 2, ..base });
    r.render(&f, &[mirror_a, mirror_b, mirror_c, yellow_wall]).unwrap();
    let two_short = centre_rgb(&r.read_output().unwrap().unwrap());
    r.set_render_experiments(RenderExperiments { diffuse_bounces: 3, ..base });
    r.render(&f, &[mirror_a, mirror_b, mirror_c, yellow_wall]).unwrap();
    let three_bounce = centre_rgb(&r.read_output().unwrap().unwrap());
    assert!(
        two_short.x < 8.0 && three_bounce.x > 40.0 && three_bounce.y > 35.0 && three_bounce.x > three_bounce.z + 25.0,
        "third specular bounce must reflect the yellow wall through mirrors B and C: b2={two_short}, b3={three_bounce}"
    );

    // 3. Architectural window (`WorldWindow`) reflects the cyan wall via Fresnel on bounce 2.
    let glass_tex = r.create_texture(&TextureDesc {
        label: "window reflection pane",
        width: 1,
        height: 1,
        format: PixelFormat::Rgba8,
        mips: vec![&[20, 20, 20, 255]],
    });
    let win_mat = r
        .create_window_material(&WindowMaterialDesc { diffuse: glass_tex, reflection: glass_tex })
        .expect("window material");
    let window_b = quad(
        &mut r,
        [Vec3::new(-8.0, 6.0, 0.0), Vec3::new(8.0, 6.0, 0.0), Vec3::new(8.0, 6.0, 10.0), Vec3::new(-8.0, 6.0, 10.0)],
        [0.1; 3],
        Shading::WorldWindow(win_mat),
        "specular window B",
    );
    r.set_render_experiments(RenderExperiments { diffuse_bounces: 1, ..base });
    r.render(&f, &[mirror_a, window_b, cyan_wall]).unwrap();
    let win_b1 = centre_rgb(&r.read_output().unwrap().unwrap());
    r.set_render_experiments(RenderExperiments { diffuse_bounces: 2, ..base });
    r.render(&f, &[mirror_a, window_b, cyan_wall]).unwrap();
    let win_b2 = centre_rgb(&r.read_output().unwrap().unwrap());
    assert!(
        win_b2.z > win_b1.z + 15.0 && win_b2.z > win_b2.x + 12.0,
        "window reflection must pick up the cyan wall on bounce 2: b1={win_b1}, b2={win_b2}"
    );
}

//! Reflection hits use path-traced sun visibility, local lamps and the world-space light cache.
use crate::{Renderer, gpu::test_support};
use blackbox_gfx::*;
use blackbox_gfx_testkit::mesh::{MeshBuilder, prelit};
use glam::{Mat4, Vec3};

const SIZE: (u32, u32) = (256, 192);

fn vulkan_rt_enabled() -> bool {
    std::env::var("BLACKBOX_RT_REFLECTIONS").as_deref() == Ok("1") && test_support::api_has_rays()
}

fn world_quad(r: &mut Renderer, corners: [Vec3; 4], colour: [f32; 3], shading: Shading, label: &str) -> Instance {
    let mut mesh = MeshBuilder::new();
    mesh.state(None, BlendMode::Opaque, shading);
    mesh.flat_quad(corners, prelit(colour, 1.0));
    Instance::new(mesh.finish().upload(r, label), Mat4::IDENTITY)
}

/// Mean RGB over a 17x17 patch around the screen centre (the mirror reflecting the target wall).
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

fn scene_frame(light_dir: Vec3) -> FrameParams {
    let eye = Vec3::new(0.0, -8.0, 4.0);
    FrameParams {
        view: glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Z),
        projection: Projection::PerspectiveInfiniteReverse {
            fov_y: 0.7,
            aspect: SIZE.0 as f32 / SIZE.1 as f32,
            near: 0.1,
        },
        camera_position: eye,
        light_dir,
        clear_color: [0.0; 3],
        fog: None,
        scattering: None,
        surface_light: Some(SurfaceLight {
            shadow_strength: 1.0,
            ambient: [0.35; 3],
            ambient_alpha: 1.0,
            diffuse: [0.65; 3],
            specular: [0.0; 3],
            specular_power: 1.0,
            reflection_scale: 1.0,
            reflective_specular_scale: 1.0,
        }),
        camera_cut: false,
        shadow_tuning: None,
    }
}

#[test]
#[ignore = "requires hardware ray queries and BLACKBOX_RT_REFLECTIONS=1"]
fn reflection_hits_take_ray_sun_shadows_local_lamps_and_cached_bounce() {
    if !vulkan_rt_enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("hardware RT renderer");
    let black = [0, 0, 0, 255];
    r.set_environment(Environment::Faces { size: 1, faces: [&black; 6] });

    // Horizontal mirror at z=0: camera (0,-8,4) looking at (0,0,0) reflects to (0,8,4).
    let mirror_mat = r.create_glossy_material(&GlossyMaterial {
        model: GlossyModel::Custom,
        surface: Some(GlossySurface { kind: SurfaceKind::Conductor, roughness: 0.04, coat: 0.0 }),
        diffuse_min: [0.0, 0.0, 0.0, 1.0],
        diffuse_range: [0.0; 4],
        specular_min: [0.0; 3],
        specular_range: [0.0; 3],
        envmap_min: 2.0,
        envmap_range: 0.0,
        ..Default::default()
    });
    let mirror = world_quad(
        &mut r,
        [
            Vec3::new(-16.0, -16.0, 0.0),
            Vec3::new(16.0, -16.0, 0.0),
            Vec3::new(16.0, 16.0, 0.0),
            Vec3::new(-16.0, 16.0, 0.0),
        ],
        [1.0; 3],
        Shading::Glossy(mirror_mat),
        "reflection lighting mirror",
    );
    // Neutral white world wall at y=8 facing -Y (normal toward the mirror).
    let wall = world_quad(
        &mut r,
        [Vec3::new(-8.0, 8.0, 0.0), Vec3::new(8.0, 8.0, 0.0), Vec3::new(8.0, 8.0, 8.0), Vec3::new(-8.0, 8.0, 8.0)],
        [0.5; 3],
        Shading::World,
        "reflected world wall",
    );
    // Overhead sun blocker at y=4, z=5.5..10: off the camera and reflection rays, on the sun ray from (0,8,4).
    let blocker = world_quad(
        &mut r,
        [
            Vec3::new(-10.0, 4.0, 5.5),
            Vec3::new(10.0, 4.0, 5.5),
            Vec3::new(10.0, 4.0, 10.0),
            Vec3::new(-10.0, 4.0, 10.0),
        ],
        [0.1; 3],
        Shading::World,
        "sun blocker for reflection",
    );

    let base = RenderExperiments {
        ray_car_reflections: true,
        paint_response: true,
        bounce_light: true,
        bounce_light_strength: 1.0,
        bounce_light_floor: 0.0,
        ..Default::default()
    };

    // 1. Ray-traced sun shadow on the reflected wall (without shadow maps).
    let sunlit_frame = scene_frame(Vec3::new(0.0, 0.8, -0.6).normalize());
    let path_no_cache = RenderExperiments { diffuse_bounces: 2, diffuse_cache: false, ..base };
    r.set_render_experiments(path_no_cache);
    r.render(&sunlit_frame, &[mirror, wall]).unwrap();
    let unoccluded = centre_rgb(&r.read_output().unwrap().unwrap());
    r.render(&sunlit_frame, &[mirror, wall, blocker]).unwrap();
    let shadowed = centre_rgb(&r.read_output().unwrap().unwrap());
    assert!(
        unoccluded.x > shadowed.x + 25.0,
        "reflection hit must cast a ray-traced sun shadow: open={unoccluded}, shadowed={shadowed}"
    );
    // Single-bounce mode leaves reflection hit lighting unchanged (no shadow maps -> blocker does not darken).
    r.set_render_experiments(RenderExperiments { diffuse_bounces: 1, diffuse_cache: false, ..base });
    r.render(&sunlit_frame, &[mirror, wall]).unwrap();
    let legacy_open = centre_rgb(&r.read_output().unwrap().unwrap());
    r.render(&sunlit_frame, &[mirror, wall, blocker]).unwrap();
    let legacy_blocked = centre_rgb(&r.read_output().unwrap().unwrap());
    assert!(
        (legacy_open.x - legacy_blocked.x).abs() < 2.0,
        "single-bounce mode must keep legacy reflection shading: open={legacy_open}, blocked={legacy_blocked}"
    );

    // 2. Local lamp illumination on the reflected wall (even during daytime).
    let back_sun_frame = scene_frame(Vec3::NEG_Y);
    r.set_render_experiments(path_no_cache);
    r.set_local_lights(&[]);
    r.render(&back_sun_frame, &[mirror, wall]).unwrap();
    let unlit_lamp = centre_rgb(&r.read_output().unwrap().unwrap());
    let green_lamp = LocalLight {
        position: [0.0, 5.0, 4.0],
        range: 12.0,
        direction: [0.0, 1.0, 0.0],
        outer_cos: 0.25,
        inner_cos: 0.75,
        color: [0.0, 2.5, 0.0],
        casts_shadow: false,
        shadow_exclude: None,
        upper_plane: None,
    };
    r.set_local_lights(&[green_lamp]);
    r.render(&back_sun_frame, &[mirror, wall]).unwrap();
    let lit_lamp = centre_rgb(&r.read_output().unwrap().unwrap());
    assert!(
        lit_lamp.y > unlit_lamp.y + 30.0 && lit_lamp.y > lit_lamp.x + 25.0,
        "reflection hit must receive local lamp lighting: unlit={unlit_lamp}, lit={lit_lamp}"
    );
    r.set_local_lights(&[]);

    // 3. Cached indirect bounce light tints the reflected wall from bright red side walls and ceiling.
    let red = [1.0, 0.04, 0.04];
    let left_red = world_quad(
        &mut r,
        [Vec3::new(-3.5, 0.0, 0.0), Vec3::new(-3.5, 8.0, 0.0), Vec3::new(-3.5, 8.0, 8.0), Vec3::new(-3.5, 0.0, 8.0)],
        red,
        Shading::Prelit,
        "red bounce left wall",
    );
    let right_red = world_quad(
        &mut r,
        [Vec3::new(3.5, 8.0, 0.0), Vec3::new(3.5, 0.0, 0.0), Vec3::new(3.5, 0.0, 8.0), Vec3::new(3.5, 8.0, 8.0)],
        red,
        Shading::Prelit,
        "red bounce right wall",
    );
    let red_roof = world_quad(
        &mut r,
        [Vec3::new(-3.5, 0.0, 8.0), Vec3::new(3.5, 0.0, 8.0), Vec3::new(3.5, 8.0, 8.0), Vec3::new(-3.5, 8.0, 8.0)],
        red,
        Shading::Prelit,
        "red bounce ceiling",
    );
    let corridor = [mirror, wall, left_red, right_red, red_roof];
    r.set_render_experiments(RenderExperiments { diffuse_bounces: 3, diffuse_paths: 4, diffuse_cache: false, ..base });
    r.render(&back_sun_frame, &corridor).unwrap();
    let without_cache = centre_rgb(&r.read_output().unwrap().unwrap());

    r.set_render_experiments(RenderExperiments { diffuse_bounces: 3, diffuse_paths: 4, diffuse_cache: true, ..base });
    for _ in 0..48 {
        r.render(&back_sun_frame, &corridor).unwrap();
    }
    let with_cache = centre_rgb(&r.read_output().unwrap().unwrap());
    assert!(
        (without_cache.x - without_cache.y).abs() < 3.0,
        "without the cache the white wall stays neutral: {without_cache}"
    );
    assert!(
        with_cache.x > with_cache.y + 12.0,
        "cached indirect bounce must tint the reflected wall red: no_cache={without_cache}, cached={with_cache}"
    );
}

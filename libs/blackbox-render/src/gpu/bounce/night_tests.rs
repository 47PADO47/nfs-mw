//! Night-time path tracing and reflections: ray-traced local lamp/headlight shadows, neon signs, glowing windows
//! and emissive vehicle lenses.
use crate::{Renderer, gpu::test_support};
use blackbox_gfx::*;
use blackbox_gfx_testkit::mesh::{MeshBuilder, prelit};
use glam::{Mat4, Vec3};

const SIZE: (u32, u32) = (256, 192);

fn vulkan_rt_enabled() -> bool {
    std::env::var("BLACKBOX_RT_REFLECTIONS").as_deref() == Ok("1") && test_support::api_has_rays()
}

fn half_float(bits: u16) -> f32 {
    let (exponent, fraction) = (i32::from((bits >> 10) & 31), f32::from(bits & 1023));
    let size = match exponent {
        0 => fraction * 2f32.powi(-24),
        _ => (1.0 + fraction / 1024.0) * 2f32.powi(exponent - 15),
    };
    match bits >> 15 {
        0 => size,
        _ => -size,
    }
}

fn centre_bounce(r: &Renderer) -> Vec3 {
    let output = &r.bounce.as_ref().expect("bounce light").images.output;
    let bytes = r.read_raw_texture(output.texture(), SIZE, 8).expect("bounce image");
    let pixel = |x: u32, y: u32| {
        let at = ((y * SIZE.0 + x) * 8) as usize;
        let channel = |c: usize| half_float(u16::from_le_bytes([bytes[at + c * 2], bytes[at + c * 2 + 1]]));
        Vec3::new(channel(0), channel(1), channel(2))
    };
    let around = |middle: u32| middle - 8..=middle + 8;
    let all: Vec<_> = around(SIZE.1 / 2).flat_map(|y| around(SIZE.0 / 2).map(move |x| (x, y))).collect();
    all.iter().map(|&(x, y)| pixel(x, y)).sum::<Vec3>() / all.len() as f32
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

fn solid_texture(r: &mut Renderer, rgba: [u8; 4], label: &str) -> TextureHandle {
    r.create_texture(&TextureDesc { label, width: 1, height: 1, format: PixelFormat::Rgba8, mips: vec![&rgba] })
}

fn textured_quad(
    r: &mut Renderer,
    corners: [Vec3; 4],
    uvs: [[f32; 2]; 4],
    colour: [f32; 3],
    texture: Option<TextureHandle>,
    shading: Shading,
    label: &str,
) -> Instance {
    let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or_zero().to_array();
    let bgra = [(colour[2] * 255.0) as u8, (colour[1] * 255.0) as u8, (colour[0] * 255.0) as u8, 255];
    let vertices: Vec<_> = corners
        .into_iter()
        .zip(uvs)
        .map(|(p, uv)| Vertex { position: p.to_array(), normal, color_bgra: bgra, uv })
        .collect();
    let mesh = r.create_mesh(&MeshDesc {
        label,
        vertices: &vertices,
        secondary_uvs: None,
        tangents: None,
        indices: &[0, 1, 2, 0, 2, 3],
        draws: vec![DrawRange {
            first_index: 0,
            index_count: 6,
            base_vertex: 0,
            texture,
            blend: BlendMode::Opaque,
            shading,
            two_sided: true,
        }],
    });
    Instance::new(mesh, Mat4::IDENTITY)
}

fn quad(r: &mut Renderer, corners: [Vec3; 4], colour: [f32; 3], shading: Shading, label: &str) -> Instance {
    let mut mesh = MeshBuilder::new();
    mesh.state(None, BlendMode::Opaque, shading);
    mesh.flat_quad(corners, prelit(colour, 1.0));
    Instance::new(mesh.finish().upload(r, label), Mat4::IDENTITY)
}

fn night_frame(eye: Vec3, target: Vec3) -> FrameParams {
    FrameParams {
        view: glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Z),
        projection: Projection::PerspectiveInfiniteReverse {
            fov_y: 0.7,
            aspect: SIZE.0 as f32 / SIZE.1 as f32,
            near: 0.1,
        },
        camera_position: eye,
        light_dir: Vec3::Z,
        clear_color: [0.0; 3],
        fog: None,
        scattering: None,
        surface_light: Some(SurfaceLight {
            shadow_strength: 1.0,
            ambient: [0.35; 3],
            ambient_alpha: 1.0,
            diffuse: [0.0; 3],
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
fn ray_traced_lamp_shadows_work_without_shadow_maps_in_paths_and_reflections() {
    if !vulkan_rt_enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("hardware RT renderer");
    let black = [0, 0, 0, 255];
    r.set_environment(Environment::Faces { size: 1, faces: [&black; 6] });

    let mirror_mat = r.create_glossy_material(&GlossyMaterial {
        model: GlossyModel::Custom,
        surface: Some(GlossySurface { kind: SurfaceKind::Conductor, roughness: 0.04, coat: 0.0 }),
        diffuse_min: [1.0, 1.0, 1.0, 1.0],
        diffuse_range: [0.0; 4],
        specular_min: [0.0; 3],
        specular_range: [0.0; 3],
        envmap_min: 2.0,
        envmap_range: 0.0,
        ..Default::default()
    });
    let mirror = quad(
        &mut r,
        [
            Vec3::new(-16.0, -16.0, 0.0),
            Vec3::new(16.0, -16.0, 0.0),
            Vec3::new(16.0, 16.0, 0.0),
            Vec3::new(-16.0, 16.0, 0.0),
        ],
        [1.0; 3],
        Shading::Glossy(mirror_mat),
        "night lamp mirror",
    );
    // Target wall at y=8 facing -Y (reflected at screen centre from eye (0,-8,4) -> (0,0,0)).
    let wall = quad(
        &mut r,
        [Vec3::new(-8.0, 8.0, 0.0), Vec3::new(8.0, 8.0, 0.0), Vec3::new(8.0, 8.0, 8.0), Vec3::new(-8.0, 8.0, 8.0)],
        [0.5; 3],
        Shading::World,
        "lamp target wall",
    );
    // Lamp at (0, 2, 4) shining +Y onto the wall; black blocker at y=5 blocks the lamp from the wall
    // (without reflecting the lamp back onto the floor), staying above the mirror reflection ray (z=2.5 at y=5).
    let lamp_blocker = quad(
        &mut r,
        [Vec3::new(-6.0, 5.0, 3.2), Vec3::new(6.0, 5.0, 3.2), Vec3::new(6.0, 5.0, 7.0), Vec3::new(-6.0, 5.0, 7.0)],
        [0.0; 3],
        Shading::Prelit,
        "lamp shadow blocker",
    );

    let frame = night_frame(Vec3::new(0.0, -8.0, 4.0), Vec3::ZERO);
    // Explicitly disable raster lamp shadow maps (`local_shadow_count: 0`): only ray queries can shadow this lamp.
    let options = RenderExperiments {
        ray_car_reflections: true,
        paint_response: true,
        bounce_light: true,
        diffuse_bounces: 2,
        diffuse_cache: false,
        bounce_light_strength: 1.0,
        bounce_light_floor: 0.0,
        experimental_night: true,
        local_shadow_count: 0,
        ..Default::default()
    };
    r.set_render_experiments(options);
    let lamp = LocalLight {
        position: [0.0, 2.0, 4.0],
        range: 14.0,
        direction: [0.0, 1.0, 0.0],
        outer_cos: 0.25,
        inner_cos: 0.75,
        color: [0.0, 3.0, 0.0],
        casts_shadow: true,
        shadow_exclude: None,
        upper_plane: None,
    };
    r.set_local_lights(&[lamp]);
    r.capture(SIZE.0, SIZE.1, &frame, &[mirror, wall]).expect("lamp open");
    let open_bounce = centre_bounce(&r);
    r.render(&frame, &[mirror, wall]).unwrap();
    let open_mirror = centre_rgb(&r.read_output().unwrap().unwrap());

    r.capture(SIZE.0, SIZE.1, &frame, &[mirror, wall, lamp_blocker]).expect("lamp blocked");
    let blocked_bounce = centre_bounce(&r);
    r.render(&frame, &[mirror, wall, lamp_blocker]).unwrap();
    let blocked_mirror = centre_rgb(&r.read_output().unwrap().unwrap());

    assert!(
        open_mirror.y > blocked_mirror.y + 8.0 && open_mirror.y > blocked_mirror.y * 4.0,
        "ray-traced lamp shadow must darken reflection even with 0 shadow maps: open={open_mirror}, blocked={blocked_mirror}"
    );
    assert!(
        open_bounce.y > blocked_bounce.y * 1.15,
        "ray-traced lamp shadow must darken bounced indirect light too: open={open_bounce}, blocked={blocked_bounce}"
    );

    // Non-shadow-casting lamp (`casts_shadow: false`) must pass straight through the blocker.
    r.set_local_lights(&[LocalLight { casts_shadow: false, ..lamp }]);
    r.render(&frame, &[mirror, wall, lamp_blocker]).unwrap();
    let unshadowed = centre_rgb(&r.read_output().unwrap().unwrap());
    assert!(
        unshadowed.y > blocked_mirror.y + 8.0 && unshadowed.y > blocked_mirror.y * 4.0,
        "casts_shadow=false must skip ray lamp occlusion: unshadowed={unshadowed}, blocked={blocked_mirror}"
    );
    r.set_local_lights(&[]);
}

#[test]
#[ignore = "requires hardware ray queries and BLACKBOX_RT_REFLECTIONS=1"]
fn night_neon_windows_and_taillights_emit_into_paths_and_reflections() {
    if !vulkan_rt_enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("hardware RT renderer");
    let black = [0, 0, 0, 255];
    r.set_environment(Environment::Faces { size: 1, faces: [&black; 6] });

    let mirror_mat = r.create_glossy_material(&GlossyMaterial {
        model: GlossyModel::Custom,
        surface: Some(GlossySurface { kind: SurfaceKind::Conductor, roughness: 0.04, coat: 0.0 }),
        diffuse_min: [1.0, 1.0, 1.0, 1.0],
        diffuse_range: [0.0; 4],
        specular_min: [0.0; 3],
        specular_range: [0.0; 3],
        envmap_min: 2.0,
        envmap_range: 0.0,
        ..Default::default()
    });
    let ground = quad(
        &mut r,
        [
            Vec3::new(-20.0, -20.0, 0.0),
            Vec3::new(20.0, -20.0, 0.0),
            Vec3::new(20.0, 20.0, 0.0),
            Vec3::new(-20.0, 20.0, 0.0),
        ],
        [0.5; 3],
        Shading::Glossy(mirror_mat),
        "night reflective road",
    );
    let base = RenderExperiments {
        ray_car_reflections: true,
        paint_response: true,
        bounce_light: true,
        diffuse_bounces: 2,
        diffuse_cache: false,
        bounce_light_strength: 1.0,
        bounce_light_floor: 0.0,
        experimental_night: true,
        enhanced_windows: true,
        ..Default::default()
    };
    let frame = night_frame(Vec3::new(0.0, -6.0, 3.0), Vec3::ZERO);

    // 1. Blue neon sign (`WorldEmissive`) lights the ground blue in path tracing.
    let cyan_tex = solid_texture(&mut r, [20, 140, 255, 255], "neon cyan");
    let mut neon = textured_quad(
        &mut r,
        [Vec3::new(-5.0, 5.0, 0.5), Vec3::new(5.0, 5.0, 0.5), Vec3::new(5.0, 5.0, 6.5), Vec3::new(-5.0, 5.0, 6.5)],
        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        [0.2; 3],
        Some(cyan_tex),
        Shading::WorldEmissive,
        "night neon sign",
    );
    r.set_render_experiments(base);
    neon.emission = 0.0;
    r.capture(SIZE.0, SIZE.1, &frame, &[ground, neon]).expect("neon off");
    let neon_off = centre_bounce(&r);
    neon.emission = 0.6;
    r.capture(SIZE.0, SIZE.1, &frame, &[ground, neon]).expect("neon on");
    let neon_on = centre_bounce(&r);
    assert!(
        neon_on.z > neon_off.z * 1.5 && neon_on.z > neon_on.x * 1.4,
        "neon sign must cast blue indirect light into paths: off={neon_off}, on={neon_on}"
    );

    // 2. Architectural window (`WorldWindow`) with room origin (2,2,2) -> room_seed = 0.845 > 0.42 glows warm at night.
    let win_tex = solid_texture(&mut r, [200, 200, 200, 255], "lit window pane");
    let win_mat = r
        .create_window_material(&WindowMaterialDesc { diffuse: win_tex, reflection: win_tex })
        .expect("window material");
    // Align UV origin to (2, 2, 2) while placing the quad right in front of the camera/mirror at y=5, x=-4..4, z=0..6.
    // world(u, v) = (2, 2, 2) + (8, 0, 0)*u + (0, 0, 6)*v -> at u=0..1, v=0..1: x=2..10, y=2, z=2..8.
    // Eye (6,-3,5) -> mirror (6,0,0) reflects to y=2, z=3.33, right inside the window pane.
    let win_frame = night_frame(Vec3::new(6.0, -3.0, 5.0), Vec3::new(6.0, 0.0, 0.0));
    let win_quad = textured_quad(
        &mut r,
        [Vec3::new(2.0, 2.0, 2.0), Vec3::new(10.0, 2.0, 2.0), Vec3::new(10.0, 2.0, 8.0), Vec3::new(2.0, 2.0, 8.0)],
        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        [0.1; 3],
        None,
        Shading::WorldWindow(win_mat),
        "lit night window",
    );
    r.set_render_experiments(RenderExperiments { enhanced_windows: false, ..base });
    r.capture(SIZE.0, SIZE.1, &win_frame, &[ground, win_quad]).expect("window off");
    let win_bounce_off = centre_bounce(&r);
    r.render(&win_frame, &[ground, win_quad]).unwrap();
    let win_reflect_off = centre_rgb(&r.read_output().unwrap().unwrap());

    r.set_render_experiments(RenderExperiments { enhanced_windows: true, ..base });
    r.capture(SIZE.0, SIZE.1, &win_frame, &[ground, win_quad]).expect("window on");
    let win_bounce_on = centre_bounce(&r);
    r.render(&win_frame, &[ground, win_quad]).unwrap();
    let win_reflect_on = centre_rgb(&r.read_output().unwrap().unwrap());
    assert!(
        win_bounce_on.x > win_bounce_off.x * 1.4 && win_bounce_on.x > win_bounce_on.z * 1.15,
        "enhanced night window must cast warm indirect light: off={win_bounce_off}, on={win_bounce_on}"
    );
    assert!(
        win_reflect_on.x > win_reflect_off.x + 12.0 && win_reflect_on.x > win_reflect_on.z * 1.35,
        "enhanced night window must glow warm in reflections: off={win_reflect_off}, on={win_reflect_on}"
    );

    // 3. Emissive vehicle brake light (`SurfaceKind::EmissiveRed`) glows red in paths and reflections.
    let red_tex = solid_texture(&mut r, [245, 25, 20, 255], "brake lens");
    let tail_mat = r.create_glossy_material(&GlossyMaterial {
        model: GlossyModel::Custom,
        surface: Some(GlossySurface { kind: SurfaceKind::EmissiveRed, roughness: 0.2, coat: 0.0 }),
        diffuse_min: [0.1, 0.02, 0.02, 1.0],
        ..Default::default()
    });
    let tail_quad = textured_quad(
        &mut r,
        [Vec3::new(-4.0, 5.0, 0.5), Vec3::new(4.0, 5.0, 0.5), Vec3::new(4.0, 5.0, 5.5), Vec3::new(-4.0, 5.0, 5.5)],
        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        [1.0; 3],
        Some(red_tex),
        Shading::Glossy(tail_mat),
        "brake taillight panel",
    );
    r.set_render_experiments(base);
    r.capture(SIZE.0, SIZE.1, &frame, &[ground, tail_quad]).expect("taillight bounce");
    let tail_bounce = centre_bounce(&r);
    r.render(&frame, &[ground, tail_quad]).unwrap();
    let tail_reflect = centre_rgb(&r.read_output().unwrap().unwrap());
    assert!(tail_bounce.x > tail_bounce.y * 1.4, "emissive taillight must cast red indirect light: {tail_bounce}");
    assert!(
        tail_reflect.x > tail_reflect.y + 10.0 && tail_reflect.x > tail_reflect.y * 3.0,
        "emissive taillight must glow red in reflections: {tail_reflect}"
    );
}

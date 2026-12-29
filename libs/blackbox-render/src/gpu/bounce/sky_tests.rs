//! Path-tracing and bounce-light miss rays sample the rendered directional sky (atmosphere, clouds and fog).
use crate::{Renderer, gpu::test_support};
use blackbox_gfx::*;
use blackbox_gfx_testkit::mesh::{MeshBuilder, prelit};
use glam::{Mat4, Vec3, Vec4};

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

/// Mean `(r, g, b, tag)` of `bounce_map` around the image centre.
fn centre_bounce(r: &Renderer) -> Vec4 {
    let output = &r.bounce.as_ref().expect("bounce light").images.output;
    let bytes = r.read_raw_texture(output.texture(), SIZE, 8).expect("bounce image");
    let pixel = |x: u32, y: u32| {
        let at = ((y * SIZE.0 + x) * 8) as usize;
        let channel = |c: usize| half_float(u16::from_le_bytes([bytes[at + c * 2], bytes[at + c * 2 + 1]]));
        Vec4::new(channel(0), channel(1), channel(2), channel(3))
    };
    let around = |middle: u32| middle - 8..=middle + 8;
    let all: Vec<_> = around(SIZE.1 / 2).flat_map(|y| around(SIZE.0 / 2).map(move |x| (x, y))).collect();
    all.iter().map(|&(x, y)| pixel(x, y)).sum::<Vec4>() / all.len() as f32
}

fn quad(r: &mut Renderer, corners: [Vec3; 4], colour: [f32; 3], shading: Shading, label: &str) -> Instance {
    let mut mesh = MeshBuilder::new();
    mesh.state(None, BlendMode::Opaque, shading);
    mesh.flat_quad(corners, prelit(colour, 1.0));
    Instance::new(mesh.finish().upload(r, label), Mat4::IDENTITY)
}

fn look(eye: Vec3, target: Vec3, sun: Vec3) -> FrameParams {
    FrameParams {
        view: glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Z),
        projection: Projection::PerspectiveInfiniteReverse {
            fov_y: 0.45,
            aspect: SIZE.0 as f32 / SIZE.1 as f32,
            near: 0.1,
        },
        camera_position: eye,
        light_dir: -sun.normalize(),
        clear_color: [0.35, 0.38, 0.42],
        fog: None,
        scattering: None,
        surface_light: Some(SurfaceLight {
            shadow_strength: 1.0,
            ambient: [0.40; 3],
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
fn miss_rays_take_directional_sunset_occlusion_and_clouds_from_the_rendered_sky() {
    if !vulkan_rt_enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("hardware RT renderer");
    // Register a base sky material so `Sky` and its GPU `cloud_map` are initialised.
    let white = r.create_texture(&TextureDesc {
        label: "sky test white",
        width: 1,
        height: 1,
        format: PixelFormat::Rgba8,
        mips: vec![&[255; 4]],
    });
    r.create_sky_material(&SkyMaterialDesc { kind: SkyLayerKind::Base, diffuse: white, miscellaneous: white })
        .expect("base sky material");

    // Wall A at x=0 facing +X (toward the low eastern sunset); Wall B at x=0 facing -X (toward the cool western sky).
    let east_wall = quad(
        &mut r,
        [Vec3::new(0.0, -4.0, 0.0), Vec3::new(0.0, 4.0, 0.0), Vec3::new(0.0, 4.0, 8.0), Vec3::new(0.0, -4.0, 8.0)],
        [0.5; 3],
        Shading::World,
        "east-facing wall",
    );
    let west_wall = quad(
        &mut r,
        [Vec3::new(0.0, 4.0, 0.0), Vec3::new(0.0, -4.0, 0.0), Vec3::new(0.0, -4.0, 8.0), Vec3::new(0.0, 4.0, 8.0)],
        [0.5; 3],
        Shading::World,
        "west-facing wall",
    );
    // Dark wall blocking the eastern sunset horizon in front of `east_wall` without blocking the camera.
    let blocker = quad(
        &mut r,
        [Vec3::new(3.0, -8.0, 0.0), Vec3::new(3.0, 8.0, 0.0), Vec3::new(3.0, 8.0, 12.0), Vec3::new(3.0, -8.0, 12.0)],
        [0.02; 3],
        Shading::Prelit,
        "sunset horizon blocker",
    );

    let sunset_sun = Vec3::new(0.99, 0.0, 0.14).normalize();
    let east_frame = look(Vec3::new(2.2, 0.0, 4.0), Vec3::new(0.0, 0.0, 4.0), sunset_sun);
    let west_frame = look(Vec3::new(-2.2, 0.0, 4.0), Vec3::new(0.0, 0.0, 4.0), sunset_sun);

    let options = RenderExperiments {
        bounce_light: true,
        diffuse_bounces: 2,
        diffuse_cache: false,
        bounce_light_strength: 1.0,
        bounce_light_floor: 0.0,
        world_skylight: true,
        ..Default::default()
    };
    r.set_render_experiments(options);

    // 1. Clear sunset sky: east wall warms up, west wall cools down, bounce_map alpha == 2.0.
    let clear_sunset = SkyState {
        enhanced: true,
        cloud_coverage: 0.0,
        sky_sunset_warmth: 1.4,
        sky_brightness: 1.0,
        celestial_sun: Some(sunset_sun.to_array()),
        ..Default::default()
    };
    r.set_sky_state(clear_sunset);
    r.capture(SIZE.0, SIZE.1, &east_frame, &[east_wall]).expect("east clear");
    let east_clear = centre_bounce(&r);
    assert!(
        r.sky.as_ref().and_then(crate::gpu::sky::Sky::cloud_map_ready).is_some(),
        "cloud_map must be ready before bounce_light traces"
    );
    r.capture(SIZE.0, SIZE.1, &west_frame, &[west_wall]).expect("west clear");
    let west_clear = centre_bounce(&r);
    assert!(east_clear.w > 1.9 && west_clear.w > 1.9, "enhanced sky marks alpha=2: {east_clear}, {west_clear}");
    let east_warmth = east_clear.x / east_clear.z.max(1e-4);
    let west_warmth = west_clear.x / west_clear.z.max(1e-4);
    assert!(
        east_clear.x > east_clear.z && west_clear.z > west_clear.x && east_warmth > west_warmth * 1.20,
        "sunset must warm the sunward wall and cool the opposite wall: east={east_clear} (r/b={east_warmth:.2}), west={west_clear} (r/b={west_warmth:.2})"
    );

    // 2. Occlusion: blocking the eastern horizon must darken the east wall and remove the sunset glow,
    // without unoccluded SH skylight leaking through the blocker.
    let open_screen = r.capture(SIZE.0, SIZE.1, &east_frame, &[east_wall]).expect("east open screen");
    let blocked_screen = r.capture(SIZE.0, SIZE.1, &east_frame, &[east_wall, blocker]).expect("east blocked");
    let east_blocked = centre_bounce(&r);
    assert!(
        east_blocked.x < east_clear.x * 0.65,
        "horizon blocker must cut sunset skylight: open={east_clear}, blocked={east_blocked}"
    );
    let mid = ((SIZE.1 / 2 * SIZE.0 + SIZE.0 / 2) * 4) as usize;
    assert!(
        blocked_screen[mid] + 15 < open_screen[mid],
        "blocked wall must darken on screen too: open={:?}, blocked={:?}",
        &open_screen[mid..mid + 3],
        &blocked_screen[mid..mid + 3]
    );

    // 3. Overcast cloud cover from GPU `cloud_map` softens the directional sunset contrast.
    r.set_sky_state(SkyState { cloud_coverage: 1.0, ..clear_sunset });
    r.capture(SIZE.0, SIZE.1, &east_frame, &[east_wall]).expect("east overcast");
    let east_overcast = centre_bounce(&r);
    r.capture(SIZE.0, SIZE.1, &west_frame, &[west_wall]).expect("west overcast");
    let west_overcast = centre_bounce(&r);
    let clear_contrast = (east_clear.x / east_clear.z.max(1e-4)) - (west_clear.x / west_clear.z.max(1e-4));
    let overcast_contrast =
        (east_overcast.x / east_overcast.z.max(1e-4)) - (west_overcast.x / west_overcast.z.max(1e-4));
    assert!(
        overcast_contrast < clear_contrast * 0.6,
        "full overcast must reduce directional sky tint: clear={clear_contrast:.2}, overcast={overcast_contrast:.2}, east_ov={east_overcast}, west_ov={west_overcast}"
    );

    // 4. Authored (non-enhanced) sky falls back to flat ambient and marks alpha == 1.25 (paths).
    r.set_sky_state(SkyState { enhanced: false, ..clear_sunset });
    r.capture(SIZE.0, SIZE.1, &east_frame, &[east_wall]).expect("east flat");
    let east_flat = centre_bounce(&r);
    r.capture(SIZE.0, SIZE.1, &west_frame, &[west_wall]).expect("west flat");
    let west_flat = centre_bounce(&r);
    assert!(
        (east_flat.w - 1.25).abs() < 0.05 && (west_flat.w - 1.25).abs() < 0.05,
        "non-enhanced sky keeps the plain path tag: {east_flat}, {west_flat}"
    );
    assert!(
        (east_flat.x - east_flat.z).abs() < 0.05 && (west_flat.x - west_flat.z).abs() < 0.05,
        "non-enhanced sky stays neutral: east={east_flat}, west={west_flat}"
    );
}

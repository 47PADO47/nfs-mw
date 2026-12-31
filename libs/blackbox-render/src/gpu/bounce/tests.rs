use crate::{Renderer, gpu::test_support};
use blackbox_gfx::*;
use blackbox_gfx_testkit::mesh::{MeshBuilder, prelit};
use glam::{Mat4, Vec3};

const SIZE: (u32, u32) = (320, 240);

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

/// The mean bounce factor of the 21-by-21 pixels around the image centre.
fn centre(r: &Renderer) -> Vec3 {
    let output = &r.bounce.as_ref().expect("bounce light").images.output;
    let bytes = r.read_raw_texture(output.texture(), SIZE, 8).expect("bounce image");
    let pixel = |x: u32, y: u32| {
        let at = ((y * SIZE.0 + x) * 8) as usize;
        let channel = |c: usize| half_float(u16::from_le_bytes([bytes[at + c * 2], bytes[at + c * 2 + 1]]));
        Vec3::new(channel(0), channel(1), channel(2))
    };
    let around = |middle: u32| middle - 10..=middle + 10;
    let all: Vec<_> = around(SIZE.1 / 2).flat_map(|y| around(SIZE.0 / 2).map(move |x| (x, y))).collect();
    all.iter().map(|&(x, y)| pixel(x, y)).sum::<Vec3>() / all.len() as f32
}

fn quad(r: &mut Renderer, corners: [Vec3; 4], colour: [f32; 3]) -> Instance {
    let mut mesh = MeshBuilder::new();
    mesh.state(None, BlendMode::Opaque, Shading::Prelit);
    mesh.flat_quad(corners, prelit(colour, 1.0));
    Instance::new(mesh.finish().upload(r, "bounce light surface"), Mat4::IDENTITY)
}

fn level(size: f32, height: f32) -> [Vec3; 4] {
    [(-size, -size), (size, -size), (size, size), (-size, size)].map(|(x, y)| Vec3::new(x, y, height))
}

fn vulkan_rt_enabled() -> bool {
    std::env::var("BLACKBOX_RT_REFLECTIONS").as_deref() == Ok("1") && test_support::api_has_rays()
}

fn painted(r: &mut Renderer, corners: [Vec3; 4]) -> Instance {
    let mut mesh = MeshBuilder::new();
    mesh.state(None, BlendMode::Opaque, Shading::World);
    mesh.flat_quad(corners, prelit([0.8; 3], 1.0));
    Instance::new(mesh.finish().upload(r, "diffuse reflector"), Mat4::IDENTITY)
}

/// From a height straight down on the origin, with the sun below the ground.
fn looking_down(height: f32) -> FrameParams {
    let eye = Vec3::Z * height;
    FrameParams {
        view: glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Y),
        projection: Projection::PerspectiveInfiniteReverse { fov_y: 0.7, aspect: 4.0 / 3.0, near: 0.1 },
        camera_position: eye,
        light_dir: Vec3::X,
        clear_color: [0.0; 3],
        fog: None,
        scattering: None,
        surface_light: None,
        camera_cut: false,
        shadow_tuning: None,
    }
}

#[test]
#[ignore = "requires Vulkan RT and BLACKBOX_RT_REFLECTIONS=1"]
fn a_roof_darkens_the_ground_below_it_and_a_red_wall_tints_it() {
    if !vulkan_rt_enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("Vulkan RT renderer");
    let ground = quad(&mut r, level(40.0, 0.0), [0.2; 3]);
    let roof = quad(&mut r, level(4.0, 2.5), [0.05; 3]);
    let wall = [(3.0, 0.0), (-3.0, 0.0), (-3.0, 6.0), (3.0, 6.0)].map(|(x, z)| Vec3::new(x, 1.0, z));
    let wall = quad(&mut r, wall, [0.9, 0.1, 0.1]);
    let eye = Vec3::new(0.0, -9.0, 1.5);
    let frame = FrameParams {
        view: glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Z),
        projection: Projection::PerspectiveInfiniteReverse { fov_y: 0.3, aspect: 320.0 / 240.0, near: 0.1 },
        camera_position: eye,
        light_dir: Vec3::NEG_Z,
        clear_color: [0.0; 3],
        fog: None,
        scattering: None,
        surface_light: None,
        camera_cut: false,
        shadow_tuning: None,
    };
    let options = RenderExperiments {
        bounce_light: true,
        bounce_light_strength: 1.0,
        bounce_light_floor: 0.0,
        ..Default::default()
    };
    r.set_render_experiments(options);
    let draw = |r: &mut Renderer, instances: &[Instance]| {
        r.capture(SIZE.0, SIZE.1, &frame, instances).expect("capture");
        centre(r)
    };
    let open = draw(&mut r, &[ground]);
    assert!(open.min_element() > 1.0 && open.max_element() < 1.2, "open ground gains a little: {open}");
    let covered = draw(&mut r, &[ground, roof]);
    assert!(covered.max_element() < 0.8 * open.min_element(), "a low roof takes most of the sky: {covered}");
    let beside = draw(&mut r, &[ground, wall]);
    assert!(beside.x > beside.y * 1.1, "the red wall tints the ground: {beside}");
    r.set_render_experiments(RenderExperiments::default());
    r.capture(SIZE.0, SIZE.1, &frame, &[ground]).expect("capture");
    assert!(r.bounce.is_none(), "switched off it frees its images");
    assert_eq!(r.shared.shadows.bounce.texture().width(), 1);
}

#[test]
#[ignore = "requires Vulkan RT and BLACKBOX_RT_REFLECTIONS=1"]
fn small_leaves_share_bounce_only_with_nearby_tree_cards() {
    if !vulkan_rt_enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("Vulkan RT renderer");
    r.set_render_experiments(RenderExperiments {
        original_world_materials: true,
        bounce_light: true,
        bounce_light_strength: 1.0,
        bounce_light_floor: 0.0,
        ..Default::default()
    });
    let eye = Vec3::Z * 7.4;
    let frame = FrameParams {
        view: glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Y),
        projection: Projection::PerspectiveInfiniteReverse { fov_y: 1.0, aspect: 4.0 / 3.0, near: 0.1 },
        camera_position: eye,
        light_dir: Vec3::NEG_Z,
        clear_color: [0.0; 3],
        fog: None,
        scattering: None,
        surface_light: None,
        camera_cut: true,
        shadow_tuning: None,
    };
    let texture = r.create_texture(&TextureDesc {
        label: "leaf",
        width: 1,
        height: 1,
        format: PixelFormat::Rgba8,
        mips: vec![&[255; 4]],
    });
    let mut tree = |size, height| {
        let mut mesh = MeshBuilder::new();
        mesh.state(Some(texture), BlendMode::AlphaTest, Shading::Tree);
        mesh.flat_quad(level(size, height), [255; 4]);
        Instance::new(mesh.finish().upload(&mut r, "tree card"), Mat4::IDENTITY)
    };
    // At this projection the front card covers four pixels across, each just below the normal
    // area threshold. The sky-lit cards behind it have a large enough footprint to trace.
    let leaf = tree(0.06, 0.8);
    let nearby = tree(10.0, 0.0);
    let distant = tree(10.0, -7.0);
    let solid = quad(&mut r, level(10.0, 0.0), [0.2; 3]);
    let mut factor = |background| {
        r.capture(SIZE.0, SIZE.1, &frame, &[background, leaf]).expect("capture");
        let output = &r.bounce.as_ref().unwrap().images.output;
        let bytes = r.read_raw_texture(output.texture(), SIZE, 8).unwrap();
        let at = ((SIZE.1 / 2 * SIZE.0 + SIZE.0 / 2) * 8) as usize;
        half_float(u16::from_le_bytes([bytes[at], bytes[at + 1]]))
    };
    let shared = factor(nearby);
    assert!(shared > 1.04, "isolated leaf lost the crown's light: {shared}");
    for other in [solid, distant] {
        let neutral = factor(other);
        assert!((neutral - 1.0).abs() < 0.01, "background light leaked onto the leaf: {neutral}");
    }
}

// The temporal pass stores its sample count in alpha after the first blur. Read the centre row in half-resolution cells.
fn history_row(r: &Renderer) -> Vec<f32> {
    let images = &r.bounce.as_ref().expect("bounce light").images;
    let size = super::Images::half(images.size);
    let bytes = r.read_raw_texture(images.last_history().texture(), size, 8).expect("bounce history");
    let row = bytes.chunks_exact(8 * size.0 as usize).nth(size.1 as usize / 2).unwrap();
    row.as_chunks::<8>().0.iter().map(|p| half_float(u16::from_le_bytes([p[6], p[7]]))).collect()
}

#[test]
#[ignore = "requires Vulkan RT and BLACKBOX_RT_REFLECTIONS=1"]
fn zoom_keeps_bounce_on_moving_surfaces_but_not_on_the_ground_they_uncover() {
    if !vulkan_rt_enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("Vulkan RT renderer");
    let ground = quad(&mut r, level(10.0, 0.0), [0.2; 3]);
    let mut moving = quad(&mut r, level(0.5, 1.0), [0.7; 3]);
    moving.key = InstanceKey::new(1, 0);
    r.set_render_experiments(RenderExperiments { bounce_light: true, ..Default::default() });

    let eye = Vec3::Z * 6.0;
    let frame = |fov_y, camera_cut| FrameParams {
        view: glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Y),
        projection: Projection::PerspectiveInfiniteReverse { fov_y, aspect: 4.0 / 3.0, near: 0.1 },
        camera_position: eye,
        light_dir: Vec3::NEG_Z,
        clear_color: [0.0; 3],
        fog: None,
        scattering: None,
        surface_light: None,
        camera_cut,
        shadow_tuning: None,
    };
    for i in 0..8 {
        r.render(&frame(1.08 - i as f32 * 0.01, false), &[ground, moving]).unwrap();
    }
    // Move the raised square across the image as the camera zooms in. Its new centre is 35 cells to the right.
    moving.transform = Mat4::from_translation(Vec3::X * 1.6);
    r.render(&frame(1.0, false), &[ground, moving]).unwrap();
    let row = history_row(&r);
    let mid = row.len() / 2;
    assert!(row[mid - 35] >= 4.0, "stationary ground lost history during zoom");
    assert!(row[mid + 35] >= 4.0, "the moving surface lost its own history");
    assert_eq!(row[mid], 1.0, "newly visible ground inherited the moving surface");
    r.render(&frame(0.99, true), &[ground, moving]).unwrap();
    assert_eq!(history_row(&r)[mid + 35], 1.0, "a camera cut must discard history");
}

// Looking under a finite canopy. A path can leave through the sides only after
// returning to the floor. With the sun disabled that energy must come from the sky.
#[test]
#[ignore = "requires hardware ray queries and BLACKBOX_RT_REFLECTIONS=1"]
fn diffuse_paths_reach_the_sky_after_two_surface_hits() {
    assert!(vulkan_rt_enabled());
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("hardware RT renderer");
    let scene = [painted(&mut r, level(40.0, 0.0)), painted(&mut r, level(3.5, 2.5))];
    let frame = looking_down(1.8);
    let measure = |r: &mut Renderer, diffuse_bounces, diffuse_artistic| {
        r.set_render_experiments(RenderExperiments {
            bounce_light: true,
            diffuse_bounces,
            diffuse_artistic,
            bounce_light_floor: 0.0,
            ..Default::default()
        });
        r.capture(SIZE.0, SIZE.1, &frame, &scene).expect("capture");
        centre(r)
    };
    let two = measure(&mut r, 2, false);
    let three = measure(&mut r, 3, false);
    let artistic = measure(&mut r, 3, true);
    assert!(three.is_finite() && three.max_element() < 2.0);
    assert!(three.x > two.x + 0.02, "the third segment must reach more sky");
    assert!(artistic.x < three.x, "the painted shade attenuates reflected light");
    for _ in 0..4 {
        r.render(&frame, &scene).unwrap();
    }
    let mid = SIZE.0 as usize / 4;
    assert!(history_row(&r)[mid] > 1.0);
    r.set_render_experiments(RenderExperiments {
        bounce_light: true,
        diffuse_bounces: 3,
        diffuse_artistic: true,
        diffuse_paths: 8,
        ..Default::default()
    });
    r.render(&frame, &scene).unwrap();
    assert_eq!(history_row(&r)[mid], 1.0);
    assert!(centre(&r).is_finite());
    r.render(&frame, &scene).unwrap();
    assert!(history_row(&r)[mid] > 1.0);
    r.set_render_experiments(RenderExperiments { bounce_light: true, diffuse_bounces: 2, ..Default::default() });
    r.render(&frame, &scene).unwrap();
    assert_eq!(history_row(&r)[mid], 1.0);
}

/// The bounce factor below the middle of the picture after `frames` live frames.
fn after(r: &mut Renderer, frame: &FrameParams, scene: &[Instance], options: RenderExperiments, frames: usize) -> f32 {
    r.set_render_experiments(RenderExperiments { bounce_light: true, bounce_light_floor: 0.0, ..options });
    for _ in 0..frames {
        r.render(frame, scene).unwrap();
    }
    centre(r).x
}

#[test]
#[ignore = "requires hardware ray queries and BLACKBOX_RT_REFLECTIONS=1"]
fn places_that_remember_their_light_give_what_long_paths_find() {
    assert!(vulkan_rt_enabled());
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("hardware RT renderer");
    let scene = [painted(&mut r, level(40.0, 0.0)), painted(&mut r, level(3.5, 2.5))];
    let frame = looking_down(1.8);
    let paths = RenderExperiments { diffuse_bounces: 3, diffuse_cache: false, ..Default::default() };
    let long = after(&mut r, &frame, &scene, paths, 60);
    let kept = after(&mut r, &frame, &scene, RenderExperiments { diffuse_cache: true, ..paths }, 120);
    // The light goes on after the third surface, so there is a little more of it.
    assert!(kept > long * 0.98 && kept < long * 1.2, "{long} by paths, {kept} with the cache");
    r.forget_world_light();
    let pass = r.bounce.as_ref().expect("bounce light");
    assert!(pass.cache.is_none() && pass.previous.is_none(), "a world that is gone leaves no light behind");
}

#[test]
#[ignore = "requires hardware ray queries and BLACKBOX_RT_REFLECTIONS=1"]
fn no_light_comes_through_the_walls_of_a_closed_room() {
    assert!(vulkan_rt_enabled());
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("hardware RT renderer");
    let mut scene = vec![painted(&mut r, level(4.0, 0.0)), painted(&mut r, level(4.0, 3.0))];
    // Bright ground just outside, less than a cell away from the floor inside.
    scene.push(painted(&mut r, level(40.0, -0.1)));
    for (a, b) in
        [((-4.0, -4.0), (4.0, -4.0)), ((4.0, -4.0), (4.0, 4.0)), ((4.0, 4.0), (-4.0, 4.0)), ((-4.0, 4.0), (-4.0, -4.0))]
    {
        let corner = |(x, y): (f32, f32), z| Vec3::new(x, y, z);
        scene.push(painted(&mut r, [corner(a, -0.1), corner(b, -0.1), corner(b, 3.0), corner(a, 3.0)]));
    }
    let frame = looking_down(1.8);
    let kept = RenderExperiments { diffuse_bounces: 3, diffuse_cache: true, ..Default::default() };
    let dark = after(&mut r, &frame, &scene, RenderExperiments { diffuse_cache: false, ..kept }, 60);
    let cached = after(&mut r, &frame, &scene, kept, 120);
    assert!(cached < dark + 0.03, "{dark} by paths, {cached} with the cache");
}

#[cfg(windows)]
#[test]
#[ignore = "needs a Radeon under Direct3D 12, AMD's DLLs and BLACKBOX_RT_REFLECTIONS=1"]
fn ray_regeneration_gives_what_the_present_filter_gives() {
    if !vulkan_rt_enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let options = crate::RendererOptions { backend: crate::Backend::Dx12, ..test_support::options() };
    let mut r = Renderer::headless(SIZE, options).expect("hardware RT renderer");
    if r.regeneration.runtime(&r.adapter, &r.device).is_none() {
        eprintln!("skipping: no Ray Regeneration here");
        return;
    }
    let scene = [painted(&mut r, level(40.0, 0.0)), painted(&mut r, level(3.5, 2.5))];
    let frame = looking_down(1.8);
    let filtered = after(&mut r, &frame, &scene, RenderExperiments::default(), 40);
    let options = RenderExperiments { diffuse_regeneration: true, ..Default::default() };
    let denoised = after(&mut r, &frame, &scene, options, 40);
    let ran = r.bounce.as_ref().and_then(|b| b.regeneration.as_ref()).map(|p| p.frames());
    eprintln!("present filter {filtered}, Ray Regeneration {denoised}, frames denoised {ran:?}");
    assert!(ran.is_some_and(|frames| frames >= 30), "the denoiser did not run: {ran:?}");
    assert!((denoised / filtered - 1.0).abs() < 0.1, "{filtered} by the filter, {denoised} regenerated");
}

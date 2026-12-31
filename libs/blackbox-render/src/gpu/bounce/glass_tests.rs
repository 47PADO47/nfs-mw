//! Stage 6 (glass & transparent surfaces): architectural windows read `bounce_map` only when in the depth prepass,
//! blended car glass samples the 3D light cache instead of background `bounce_map`, and TLAS car glass reflects via
//! Fresnel, transmits behind-the-pane radiance, and lets sun/bounce rays pass through.
use crate::{Renderer, gpu::test_support};
use blackbox_gfx::*;
use blackbox_gfx_testkit::mesh::{MeshBuilder, prelit};
use glam::{Mat4, Vec3};

const SIZE: (u32, u32) = (256, 192);

fn vulkan_rt_enabled() -> bool {
    std::env::var("BLACKBOX_RT_REFLECTIONS").as_deref() == Ok("1") && test_support::api_has_rays()
}

fn quad(
    r: &mut Renderer,
    corners: [Vec3; 4],
    colour: [f32; 3],
    blend: BlendMode,
    shading: Shading,
    label: &str,
) -> Instance {
    let mut mesh = MeshBuilder::new();
    mesh.state(None, blend, shading);
    mesh.flat_quad(corners, prelit(colour, 1.0));
    Instance::new(mesh.finish().upload(r, label), Mat4::IDENTITY)
}

fn mean_rgb(image: &RgbaImage, cx: u32, cy: u32, half: u32) -> Vec3 {
    let mut sum = Vec3::ZERO;
    let mut count = 0.0;
    for y in cy - half..=cy + half {
        for x in cx - half..=cx + half {
            let p = image.pixel(x, y).expect("sample pixel");
            sum += Vec3::new(f32::from(p[0]), f32::from(p[1]), f32::from(p[2]));
            count += 1.0;
        }
    }
    sum / count
}

fn frame(eye: Vec3, target: Vec3, light_dir: Vec3, surface_light: Option<SurfaceLight>) -> FrameParams {
    FrameParams {
        view: glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Z),
        projection: Projection::PerspectiveInfiniteReverse {
            fov_y: 0.65,
            aspect: SIZE.0 as f32 / SIZE.1 as f32,
            near: 0.1,
        },
        camera_position: eye,
        light_dir,
        clear_color: [0.0; 3],
        fog: None,
        scattering: None,
        surface_light,
        camera_cut: false,
        shadow_tuning: None,
    }
}

#[test]
#[ignore = "requires hardware ray queries and BLACKBOX_RT_REFLECTIONS=1"]
fn architectural_windows_take_bounce_only_when_in_prepass() {
    if !vulkan_rt_enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("hardware RT renderer");
    let tex = r.create_texture(&TextureDesc {
        label: "window bounce test",
        width: 1,
        height: 1,
        format: PixelFormat::Rgba8,
        mips: vec![&[180, 180, 180, 255]],
    });
    let zero_refl = r.create_texture(&TextureDesc {
        label: "window zero refl",
        width: 1,
        height: 1,
        format: PixelFormat::Rgba8,
        mips: vec![&[0, 0, 0, 255]],
    });
    let win_mat =
        r.create_window_material(&WindowMaterialDesc { diffuse: tex, reflection: zero_refl }).expect("window material");

    // Floor at z = 0 (`WorldWindow`, opaque) and a dark enclosing ceiling at z = 2.
    let floor_opaque = quad(
        &mut r,
        [
            Vec3::new(-12.0, -12.0, 0.0),
            Vec3::new(12.0, -12.0, 0.0),
            Vec3::new(12.0, 12.0, 0.0),
            Vec3::new(-12.0, 12.0, 0.0),
        ],
        [0.5; 3],
        BlendMode::Opaque,
        Shading::WorldWindow(win_mat),
        "opaque window floor",
    );
    let roof = quad(
        &mut r,
        [
            Vec3::new(-16.0, -16.0, 2.0),
            Vec3::new(16.0, -16.0, 2.0),
            Vec3::new(16.0, 16.0, 2.0),
            Vec3::new(-16.0, 16.0, 2.0),
        ],
        [0.0; 3],
        BlendMode::Opaque,
        Shading::Prelit,
        "dark roof",
    );
    let light = Some(SurfaceLight {
        shadow_strength: 1.0,
        ambient: [0.5; 3],
        ambient_alpha: 1.0,
        diffuse: [0.0; 3],
        specular: [0.0; 3],
        specular_power: 1.0,
        reflection_scale: 0.0,
        reflective_specular_scale: 1.0,
    });
    let f = frame(Vec3::new(0.0, -3.5, 1.4), Vec3::ZERO, Vec3::NEG_Z, light);
    let opts = RenderExperiments {
        original_world_materials: true,
        bounce_light: true,
        diffuse_bounces: 2,
        diffuse_cache: false,
        ..Default::default()
    };
    // A cut drops the history, so a frame shows the light of its own scene and not a blend with the one before.
    let cut = FrameParams { camera_cut: true, ..f };
    r.set_render_experiments(opts);
    r.render(&cut, &[floor_opaque]).unwrap();
    let open = mean_rgb(&r.read_output().unwrap().unwrap(), SIZE.0 / 2, SIZE.1 / 2, 10);
    r.render(&cut, &[floor_opaque, roof]).unwrap();
    let covered = mean_rgb(&r.read_output().unwrap().unwrap(), SIZE.0 / 2, SIZE.1 / 2, 10);
    assert!(
        covered.x + 25.0 < open.x,
        "opaque WorldWindow must darken under a roof via bounce_map: open={open}, covered={covered}"
    );

    // An AlphaBlend WorldWindow (`tex.a = 1.0` so output is 100% the window itself) in front of the dark covered
    // floor must NOT steal the background floor's dark `bounce_map`.
    let floor_world = quad(
        &mut r,
        [
            Vec3::new(-12.0, -12.0, 0.0),
            Vec3::new(12.0, -12.0, 0.0),
            Vec3::new(12.0, 12.0, 0.0),
            Vec3::new(-12.0, 12.0, 0.0),
        ],
        [0.5; 3],
        BlendMode::Opaque,
        Shading::World,
        "covered backdrop floor",
    );
    let blend_pane = quad(
        &mut r,
        [Vec3::new(-2.0, -1.0, 0.3), Vec3::new(2.0, -1.0, 0.3), Vec3::new(2.0, 1.0, 0.3), Vec3::new(-2.0, 1.0, 0.3)],
        [0.5; 3],
        BlendMode::AlphaBlend,
        Shading::WorldWindow(win_mat),
        "blended window pane",
    );
    r.set_render_experiments(RenderExperiments { bounce_light: false, ..opts });
    r.render(&cut, &[floor_world, roof, blend_pane]).unwrap();
    let blend_no_bounce = mean_rgb(&r.read_output().unwrap().unwrap(), SIZE.0 / 2, SIZE.1 / 2, 8);
    r.set_render_experiments(opts);
    r.render(&cut, &[floor_world, roof, blend_pane]).unwrap();
    let blend_with_bounce = mean_rgb(&r.read_output().unwrap().unwrap(), SIZE.0 / 2, SIZE.1 / 2, 8);
    assert!(
        (blend_no_bounce - blend_with_bounce).length() < 3.0,
        "AlphaBlend WorldWindow must not steal background bounce_map: off={blend_no_bounce}, on={blend_with_bounce}"
    );
}

#[test]
#[ignore = "requires hardware ray queries and BLACKBOX_RT_REFLECTIONS=1"]
fn blended_car_glass_reflects_transmits_and_passes_sun_and_bounce_light() {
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
        diffuse_min: [1.0; 4],
        diffuse_range: [0.0; 4],
        specular_min: [0.0; 3],
        specular_range: [0.0; 3],
        envmap_min: 2.0,
        envmap_range: 0.0,
        ..Default::default()
    });
    let glass_mat = r.create_glossy_material(&GlossyMaterial {
        model: GlossyModel::Custom,
        surface: Some(GlossySurface { kind: SurfaceKind::Glass, roughness: 0.05, coat: 0.0 }),
        diffuse_min: [0.15, 0.15, 0.15, 0.25],
        diffuse_range: [0.0; 4],
        specular_min: [0.0; 3],
        specular_range: [0.0; 3],
        envmap_min: 2.0,
        envmap_range: 0.0,
        ..Default::default()
    });

    // Camera (0,-6,2) -> chrome floor (0,0,0) reflects along (0, 3, 1) -> hits glass pane at (0, 6, 2) with
    // facing = 1/sqrt(10) = 0.316 (Fresnel ~18%, transmission ~61%).
    let mirror = quad(
        &mut r,
        [Vec3::new(-4.0, -4.0, 0.0), Vec3::new(4.0, -4.0, 0.0), Vec3::new(4.0, 4.0, 0.0), Vec3::new(-4.0, 4.0, 0.0)],
        [1.0; 3],
        BlendMode::Opaque,
        Shading::Glossy(chrome_mat),
        "glass test mirror",
    );
    let glass_pane = quad(
        &mut r,
        [Vec3::new(-6.0, 3.0, 2.0), Vec3::new(6.0, 3.0, 2.0), Vec3::new(6.0, 9.0, 2.0), Vec3::new(-6.0, 9.0, 2.0)],
        [1.0; 3],
        BlendMode::AlphaBlend,
        Shading::Glossy(glass_mat),
        "blended car glass pane",
    );
    // Transmitted ray from (0,6,2) along (0,3,1) hits (0,12,4) on the green wall behind the glass.
    let behind_green = quad(
        &mut r,
        [Vec3::new(-8.0, 12.0, 2.2), Vec3::new(8.0, 12.0, 2.2), Vec3::new(8.0, 12.0, 8.0), Vec3::new(-8.0, 12.0, 8.0)],
        [0.0, 0.9, 0.0],
        BlendMode::Opaque,
        Shading::Prelit,
        "behind glass green wall",
    );
    // Reflected ray from (0,6,2) along (0,3,-1) hits (0,10.5,0.5) on the red wall below the glass.
    let reflected_red = quad(
        &mut r,
        [
            Vec3::new(-8.0, 10.5, -2.0),
            Vec3::new(8.0, 10.5, -2.0),
            Vec3::new(8.0, 10.5, 1.8),
            Vec3::new(-8.0, 10.5, 1.8),
        ],
        [0.95, 0.0, 0.0],
        BlendMode::Opaque,
        Shading::Prelit,
        "reflected red wall",
    );

    let f = frame(Vec3::new(0.0, -6.0, 2.0), Vec3::ZERO, Vec3::NEG_Z, None);
    let base = RenderExperiments {
        ray_car_reflections: true,
        paint_response: true,
        bounce_light: true,
        diffuse_cache: false,
        ..Default::default()
    };

    // 1. A single bounce skips blended glass unless cars have windows in reflections (`RayParts::cars`): then the pane
    // is a dark surface of its own that lets nothing through.
    let mut single = RenderExperiments { diffuse_bounces: 1, ..base };
    r.set_render_experiments(single);
    r.render(&f, &[mirror, glass_pane, behind_green, reflected_red]).unwrap();
    let pane = mean_rgb(&r.read_output().unwrap().unwrap(), SIZE.0 / 2, SIZE.1 / 2, 8);
    assert!(pane.max_element() < 20.0, "a reflected window must hide what is behind it: {pane}");
    single.ray_parts.cars = false;
    r.set_render_experiments(single);
    r.render(&f, &[mirror, glass_pane, behind_green, reflected_red]).unwrap();
    let legacy = mean_rgb(&r.read_output().unwrap().unwrap(), SIZE.0 / 2, SIZE.1 / 2, 8);

    // 2. Path-lit 2-bounce hits blended glass -> BOTH red Fresnel reflection AND green behind-glass transmission!
    r.set_render_experiments(RenderExperiments { diffuse_bounces: 2, ..base });
    r.render(&f, &[mirror, glass_pane, behind_green, reflected_red]).unwrap();
    let both = mean_rgb(&r.read_output().unwrap().unwrap(), SIZE.0 / 2, SIZE.1 / 2, 8);
    // Without the red wall, red drops while green transmission remains.
    r.render(&f, &[mirror, glass_pane, behind_green]).unwrap();
    let trans_only = mean_rgb(&r.read_output().unwrap().unwrap(), SIZE.0 / 2, SIZE.1 / 2, 8);
    // Without the green wall, green drops while red reflection remains.
    r.render(&f, &[mirror, glass_pane, reflected_red]).unwrap();
    let refl_only = mean_rgb(&r.read_output().unwrap().unwrap(), SIZE.0 / 2, SIZE.1 / 2, 8);
    assert!(
        legacy.x < 5.0
            && legacy.y > 100.0
            && both.x > 40.0
            && both.y > 80.0
            && trans_only.x < 15.0
            && trans_only.y > 80.0
            && refl_only.x > 40.0
            && refl_only.y < 15.0,
        "reflected car glass must combine Fresnel reflection and transmission: legacy={legacy}, both={both}, trans_only={trans_only}, refl_only={refl_only}"
    );

    // 3. Sun shadow rays and diffuse bounce rays pass cleanly through blended car glass.
    let white_floor = quad(
        &mut r,
        [
            Vec3::new(-12.0, -12.0, 0.0),
            Vec3::new(12.0, -12.0, 0.0),
            Vec3::new(12.0, 12.0, 0.0),
            Vec3::new(-12.0, 12.0, 0.0),
        ],
        [0.5; 3],
        BlendMode::Opaque,
        Shading::World,
        "sunlit test floor",
    );
    let glass_roof = quad(
        &mut r,
        [
            Vec3::new(-14.0, -14.0, 2.5),
            Vec3::new(14.0, -14.0, 2.5),
            Vec3::new(14.0, 14.0, 2.5),
            Vec3::new(-14.0, 14.0, 2.5),
        ],
        [1.0; 3],
        BlendMode::AlphaBlend,
        Shading::Glossy(glass_mat),
        "overhead glass roof",
    );
    let opaque_roof = quad(
        &mut r,
        [
            Vec3::new(-14.0, -14.0, 2.5),
            Vec3::new(14.0, -14.0, 2.5),
            Vec3::new(14.0, 14.0, 2.5),
            Vec3::new(-14.0, 14.0, 2.5),
        ],
        [0.0; 3],
        BlendMode::Opaque,
        Shading::Prelit,
        "overhead opaque roof",
    );
    let sun_frame = frame(
        Vec3::new(0.0, -3.0, 1.5),
        Vec3::ZERO,
        Vec3::NEG_Z,
        Some(SurfaceLight {
            shadow_strength: 1.0,
            ambient: [0.35; 3],
            ambient_alpha: 1.0,
            diffuse: [0.65; 3],
            specular: [0.0; 3],
            specular_power: 1.0,
            reflection_scale: 0.0,
            reflective_specular_scale: 1.0,
        }),
    );
    r.set_render_experiments(RenderExperiments {
        sun_shadows: true,
        ray_sun_shadows: true,
        bounce_light: true,
        diffuse_bounces: 2,
        diffuse_cache: false,
        ..Default::default()
    });
    r.render(&sun_frame, &[white_floor]).unwrap();
    let open_floor = mean_rgb(&r.read_output().unwrap().unwrap(), SIZE.0 / 2, SIZE.1 / 2, 10);
    r.render(&sun_frame, &[white_floor, glass_roof]).unwrap();
    let under_glass = mean_rgb(&r.read_output().unwrap().unwrap(), SIZE.0 / 2, SIZE.1 / 2, 10);
    r.render(&sun_frame, &[white_floor, opaque_roof]).unwrap();
    let under_opaque = mean_rgb(&r.read_output().unwrap().unwrap(), SIZE.0 / 2, SIZE.1 / 2, 10);
    assert!(
        (open_floor - under_glass).length() < 8.0 && under_glass.x > under_opaque.x + 40.0,
        "sun shadows and bounce rays must pass through blended car glass: open={open_floor}, glass={under_glass}, opaque={under_opaque}"
    );
}

#[test]
#[ignore = "requires hardware ray queries and BLACKBOX_RT_REFLECTIONS=1"]
fn blended_car_glass_reads_3d_light_cache_instead_of_background_bounce_map() {
    if !vulkan_rt_enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("hardware RT renderer");
    let black = [0, 0, 0, 255];
    r.set_environment(Environment::Faces { size: 1, faces: [&black; 6] });
    r.set_lighting_rig(&LightingRig {
        ambient: Vec3::splat(0.30),
        lights: [DirectionalLight { to_light: Vec3::Z, color: Vec3::ZERO }; 3],
        ..Default::default()
    });
    let pane_mat = r.create_glossy_material(&GlossyMaterial {
        model: GlossyModel::Custom,
        surface: Some(GlossySurface { kind: SurfaceKind::Glass, roughness: 0.08, coat: 0.0 }),
        diffuse_min: [0.95, 0.95, 0.95, 0.98],
        diffuse_range: [0.0; 4],
        specular_min: [0.0; 3],
        specular_range: [0.0; 3],
        envmap_min: 0.0,
        envmap_range: 0.0,
        ..Default::default()
    });
    let floor = quad(
        &mut r,
        [
            Vec3::new(-12.0, -12.0, 0.0),
            Vec3::new(12.0, -12.0, 0.0),
            Vec3::new(12.0, 12.0, 0.0),
            Vec3::new(-12.0, 12.0, 0.0),
        ],
        [0.0; 3],
        BlendMode::Opaque,
        Shading::World,
        "cache floor",
    );
    // Horizontal blended car glass close to the floor (shares the floor's 3D light-cache cell).
    let glass = quad(
        &mut r,
        [
            Vec3::new(-2.0, -2.0, 0.15),
            Vec3::new(2.0, -2.0, 0.15),
            Vec3::new(2.0, 2.0, 0.15),
            Vec3::new(-2.0, 2.0, 0.15),
        ],
        [1.0; 3],
        BlendMode::AlphaBlend,
        Shading::Glossy(pane_mat),
        "screen car glass",
    );
    let dark_roof = quad(
        &mut r,
        [
            Vec3::new(-16.0, -16.0, 3.0),
            Vec3::new(16.0, -16.0, 3.0),
            Vec3::new(16.0, 16.0, 3.0),
            Vec3::new(-16.0, 16.0, 3.0),
        ],
        [0.0; 3],
        BlendMode::Opaque,
        Shading::Prelit,
        "tunnel roof",
    );
    let f = frame(
        Vec3::new(0.0, -2.5, 2.2),
        Vec3::new(0.0, 0.0, 0.15),
        Vec3::NEG_Z,
        Some(SurfaceLight {
            shadow_strength: 1.0,
            ambient: [0.45; 3],
            ambient_alpha: 1.0,
            diffuse: [0.0; 3],
            specular: [0.0; 3],
            specular_power: 1.0,
            reflection_scale: 0.0,
            reflective_specular_scale: 1.0,
        }),
    );
    let path = RenderExperiments {
        ray_car_reflections: true,
        paint_response: true,
        bounce_light: true,
        diffuse_bounces: 2,
        diffuse_cache: true,
        ..Default::default()
    };
    // 1. Open sky: blended car glass stays bright.
    r.set_render_experiments(path);
    for _ in 0..4 {
        r.render(&f, &[floor, glass]).unwrap();
    }
    let open = mean_rgb(&r.read_output().unwrap().unwrap(), SIZE.0 / 2, SIZE.1 / 2, 10);

    // 2. Single-bounce (`diffuse_bounces = 1`): blended car glass under the roof does NOT steal the background
    //    floor's dark `bounce_map`.
    r.set_render_experiments(RenderExperiments { diffuse_bounces: 1, ..path });
    r.render(&f, &[floor, dark_roof, glass]).unwrap();
    let single_bounce_roof = mean_rgb(&r.read_output().unwrap().unwrap(), SIZE.0 / 2, SIZE.1 / 2, 10);

    // 3. Path tracing (`diffuse_bounces = 2`): blended car glass inside the dark roof enclosure darkens via its own
    //    3D world-space indirect lighting (light cache / hemisphere probe).
    r.set_render_experiments(path);
    for _ in 0..6 {
        r.render(&f, &[floor, dark_roof, glass]).unwrap();
    }
    let path_under_roof = mean_rgb(&r.read_output().unwrap().unwrap(), SIZE.0 / 2, SIZE.1 / 2, 10);
    assert!(
        (open - single_bounce_roof).length() < 3.0 && path_under_roof.x + 12.0 < open.x,
        "blended car glass must stay unaffected by background bounce_map at 1-bounce, and darken via 3D indirect lighting under a roof: open={open}, single_roof={single_bounce_roof}, path_roof={path_under_roof}"
    );
}

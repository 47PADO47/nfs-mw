//! Regressions found in review: single-bounce mode must not take the path-tracing features, two-sided leaves must not
//! shadow themselves in reflections, and the lamp shadow rays of one hit have a fixed budget
//! that goes to the lamps that light it most.
use crate::{Renderer, gpu::test_support};
use blackbox_gfx::*;
use glam::{Mat4, Vec3, Vec4};

const SIZE: (u32, u32) = (256, 192);

fn rt_enabled() -> bool {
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

fn texture(r: &mut Renderer, rgba: [u8; 4]) -> TextureHandle {
    r.create_texture(&TextureDesc {
        label: "review texture",
        width: 1,
        height: 1,
        format: PixelFormat::Rgba8,
        mips: vec![&rgba],
    })
}

/// A two-sided quad whose vertex normal follows its winding.
fn quad(
    r: &mut Renderer,
    corners: [Vec3; 4],
    texture: Option<TextureHandle>,
    shading: Shading,
    blend: BlendMode,
) -> Instance {
    let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or_zero().to_array();
    let vertices: Vec<_> = corners
        .into_iter()
        .zip([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]])
        .map(|(p, uv)| Vertex { position: p.to_array(), normal, color_bgra: [128, 128, 128, 255], uv })
        .collect();
    let mesh = r.create_mesh(&MeshDesc {
        label: "review quad",
        vertices: &vertices,
        secondary_uvs: None,
        tangents: None,
        indices: &[0, 1, 2, 0, 2, 3],
        draws: vec![DrawRange {
            first_index: 0,
            index_count: 6,
            base_vertex: 0,
            texture,
            blend,
            shading,
            two_sided: true,
        }],
    });
    Instance::new(mesh, Mat4::IDENTITY)
}

/// A flat square at z = 0.
fn floor(r: &mut Renderer, shading: Shading) -> Instance {
    let corners = [
        Vec3::new(-20.0, -20.0, 0.0),
        Vec3::new(20.0, -20.0, 0.0),
        Vec3::new(20.0, 20.0, 0.0),
        Vec3::new(-20.0, 20.0, 0.0),
    ];
    quad(r, corners, None, shading, BlendMode::Opaque)
}

/// An upright wall at y = 5 that faces the camera side.
fn wall_corners() -> [Vec3; 4] {
    [Vec3::new(-5.0, 5.0, 0.2), Vec3::new(5.0, 5.0, 0.2), Vec3::new(5.0, 5.0, 6.0), Vec3::new(-5.0, 5.0, 6.0)]
}

fn frame(eye: Vec3, sun: Vec3, diffuse: f32) -> FrameParams {
    FrameParams {
        view: glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Z),
        projection: Projection::PerspectiveInfiniteReverse {
            fov_y: 0.7,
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
            ambient: [0.35; 3],
            ambient_alpha: 1.0,
            diffuse: [diffuse; 3],
            specular: [0.0; 3],
            specular_power: 1.0,
            reflection_scale: 1.0,
            reflective_specular_scale: 1.0,
        }),
        camera_cut: false,
        shadow_tuning: None,
    }
}

fn mirror(r: &mut Renderer) -> Instance {
    let material = r.create_glossy_material(&GlossyMaterial {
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
    floor(r, Shading::Glossy(material))
}

#[test]
#[ignore = "requires hardware ray queries and BLACKBOX_RT_REFLECTIONS=1"]
fn single_bounce_takes_no_path_tracing_sky_or_emission() {
    if !rt_enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("hardware RT renderer");
    let white = texture(&mut r, [255; 4]);
    r.create_sky_material(&SkyMaterialDesc { kind: SkyLayerKind::Base, diffuse: white, miscellaneous: white })
        .expect("base sky material");
    let pane = texture(&mut r, [200, 200, 200, 255]);
    let lens = texture(&mut r, [245, 25, 20, 255]);
    let ground = floor(&mut r, Shading::World);
    let window_material =
        r.create_window_material(&WindowMaterialDesc { diffuse: pane, reflection: pane }).expect("window material");
    let window = quad(&mut r, wall_corners(), Some(pane), Shading::WorldWindow(window_material), BlendMode::Opaque);
    let painted = quad(&mut r, wall_corners(), Some(pane), Shading::Prelit, BlendMode::Opaque);
    let lamp = |r: &mut Renderer, kind| {
        let material = r.create_glossy_material(&GlossyMaterial {
            model: GlossyModel::Custom,
            surface: Some(GlossySurface { kind, roughness: 0.2, coat: 0.0 }),
            diffuse_min: [0.1, 0.02, 0.02, 1.0],
            ..Default::default()
        });
        quad(r, wall_corners(), Some(lens), Shading::Glossy(material), BlendMode::Opaque)
    };
    let lit_lens = lamp(&mut r, SurfaceKind::EmissiveRed);
    let dark_lens = lamp(&mut r, SurfaceKind::Legacy);
    let view = frame(Vec3::new(0.0, -6.0, 3.0), Vec3::new(0.99, 0.0, 0.14), 0.0);
    let options = RenderExperiments {
        bounce_light: true,
        diffuse_bounces: 1,
        bounce_light_strength: 1.0,
        bounce_light_floor: 0.0,
        experimental_night: true,
        enhanced_windows: true,
        ..Default::default()
    };
    r.set_render_experiments(options);
    let sky = SkyState { celestial_sun: Some([0.99, 0.0, 0.14]), sky_sunset_warmth: 1.4, ..Default::default() };
    let trace = |r: &mut Renderer, enhanced, wall: Instance| {
        r.set_sky_state(SkyState { enhanced, ..sky });
        r.capture(SIZE.0, SIZE.1, &view, &[ground, wall]).expect("single bounce");
        centre_bounce(r)
    };
    let authored = trace(&mut r, false, painted);
    let enhanced = trace(&mut r, true, painted);
    assert!((authored - enhanced).abs().max_element() < 0.01, "sky: {authored} against {enhanced}");
    let window = trace(&mut r, false, window);
    assert!((window - authored).abs().max_element() < 0.01, "window: {window} against painted {authored}");
    let lit = trace(&mut r, false, lit_lens);
    let dark = trace(&mut r, false, dark_lens);
    assert!((lit - dark).abs().max_element() < 0.01, "car lens: {lit} against {dark}");
}

#[test]
#[ignore = "requires hardware ray queries and BLACKBOX_RT_REFLECTIONS=1"]
fn bounce_tag_keeps_the_skylight_when_bounce_light_has_no_strength() {
    if !rt_enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("hardware RT renderer");
    let white = texture(&mut r, [255; 4]);
    r.create_sky_material(&SkyMaterialDesc { kind: SkyLayerKind::Base, diffuse: white, miscellaneous: white })
        .expect("base sky material");
    let ground = floor(&mut r, Shading::World);
    let view = frame(Vec3::new(0.0, -6.0, 3.0), Vec3::new(0.99, 0.0, 0.14), 0.0);
    r.set_sky_state(SkyState { enhanced: true, ..Default::default() });
    r.set_render_experiments(RenderExperiments {
        bounce_light: true,
        diffuse_bounces: 2,
        diffuse_cache: false,
        bounce_light_strength: 0.0,
        ..Default::default()
    });
    r.capture(SIZE.0, SIZE.1, &view, &[ground]).expect("no strength");
    let none = centre_bounce(&r);
    assert!(none.w < 1.5, "a factor of one must not replace the skylight: {none}");
}

#[test]
#[ignore = "requires hardware ray queries and BLACKBOX_RT_REFLECTIONS=1"]
fn a_leaf_seen_from_behind_does_not_shadow_itself_in_a_reflection() {
    if !rt_enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("hardware RT renderer");
    let black = [0, 0, 0, 255];
    r.set_environment(Environment::Faces { size: 1, faces: [&black; 6] });
    let mirror = mirror(&mut r);
    let green = texture(&mut r, [180, 180, 180, 255]);
    // The winding turns the vertex normal to +Y, away from the mirror, and the sun stands on that side.
    let corners =
        [Vec3::new(8.0, 8.0, 0.2), Vec3::new(-8.0, 8.0, 0.2), Vec3::new(-8.0, 8.0, 8.0), Vec3::new(8.0, 8.0, 8.0)];
    let leaf = quad(&mut r, corners, Some(green), Shading::World, BlendMode::AlphaTest);
    r.set_render_experiments(RenderExperiments {
        ray_car_reflections: true,
        paint_response: true,
        bounce_light: true,
        diffuse_bounces: 2,
        diffuse_cache: false,
        bounce_light_strength: 0.0,
        ..Default::default()
    });
    let mut reflected = |diffuse| {
        let view = frame(Vec3::new(0.0, -8.0, 4.0), Vec3::new(0.0, 0.8, 0.6), diffuse);
        r.render(&view, &[mirror, leaf]).unwrap();
        centre_rgb(&r.read_output().unwrap().unwrap())
    };
    let (without_sun, with_sun) = (reflected(0.0), reflected(0.65));
    assert!(with_sun.x > without_sun.x + 25.0, "the sun must reach the leaf: {without_sun} then {with_sun}");
}

#[test]
#[ignore = "requires hardware ray queries and BLACKBOX_RT_REFLECTIONS=1"]
fn the_ray_budget_of_a_hit_goes_to_the_lamps_that_light_it_most() {
    if !rt_enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("hardware RT renderer");
    let black = [0, 0, 0, 255];
    r.set_environment(Environment::Faces { size: 1, faces: [&black; 6] });
    let mirror = mirror(&mut r);
    let white = texture(&mut r, [255; 4]);
    let wall_at = |r: &mut Renderer, y: f32, low: f32, texture| {
        let corners =
            [Vec3::new(-8.0, y, low), Vec3::new(8.0, y, low), Vec3::new(8.0, y, 8.0), Vec3::new(-8.0, y, 8.0)];
        quad(r, corners, Some(texture), Shading::Prelit, BlendMode::Opaque)
    };
    let black_texture = texture(&mut r, [0, 0, 0, 255]);
    let wall = wall_at(&mut r, 8.0, 0.0, white);
    let blocker = wall_at(&mut r, 5.0, 3.2, black_texture);
    r.set_render_experiments(RenderExperiments {
        ray_car_reflections: true,
        paint_response: true,
        bounce_light: true,
        diffuse_bounces: 2,
        diffuse_cache: false,
        bounce_light_strength: 0.0,
        experimental_night: true,
        local_shadow_count: 0,
        ..Default::default()
    });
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
    let view = frame(Vec3::new(0.0, -8.0, 4.0), Vec3::Z, 0.0);
    let mut reflected = |lights: &[LocalLight]| {
        r.set_local_lights(lights);
        r.render(&view, &[mirror, wall, blocker]).unwrap();
        centre_rgb(&r.read_output().unwrap().unwrap())
    };
    let shadowed = reflected(&[lamp]);
    let open = reflected(&[LocalLight { casts_shadow: false, ..lamp }]);
    assert!(open.y > shadowed.y + 6.0, "the blocker must shadow the lamp: {shadowed} then {open}");
    // Sixteen all but dark lamps in earlier slots do not take the budget from the bright one.
    let mut lights = vec![LocalLight { color: [0.0001; 3], ..lamp }; 16];
    lights.push(lamp);
    let after_dim = reflected(&lights);
    assert!((after_dim.y - shadowed.y).abs() < 2.0, "lamp 17 must trace a ray: {shadowed} then {after_dim}");
    // Sixteen brighter lamps do, and the green one is left without a ray and shines through.
    let mut lights = vec![LocalLight { color: [12.0, 0.0, 0.0], ..lamp }; 16];
    lights.push(lamp);
    let over_budget = reflected(&lights);
    assert!((over_budget.y - open.y).abs() < 2.0, "the dimmest lamp must trace no ray: {open} then {over_budget}");
    r.set_local_lights(&[]);
}

#[test]
#[ignore = "requires hardware ray queries and BLACKBOX_RT_REFLECTIONS=1"]
fn glass_without_paint_response_does_not_block_a_reflection() {
    if !rt_enabled() {
        return;
    }
    let _gpu = test_support::serial();
    let mut r = Renderer::headless(SIZE, test_support::options()).expect("hardware RT renderer");
    let black = [0, 0, 0, 255];
    r.set_environment(Environment::Faces { size: 1, faces: [&black; 6] });
    let material = |r: &mut Renderer, kind, diffuse_min| {
        r.create_glossy_material(&GlossyMaterial {
            model: GlossyModel::Custom,
            surface: Some(GlossySurface { kind, roughness: 0.04, coat: 0.0 }),
            diffuse_min,
            envmap_min: 2.0,
            ..Default::default()
        })
    };
    let chrome = material(&mut r, SurfaceKind::Conductor, [0.0, 0.0, 0.0, 1.0]);
    let glass = material(&mut r, SurfaceKind::Glass, [0.15, 0.15, 0.15, 0.25]);
    let mirror = floor(&mut r, Shading::Glossy(chrome));
    // The reflection at the origin goes through the pane at (0, 6, 2) to the green wall at (0, 12, 4).
    let corners =
        [Vec3::new(-6.0, 3.0, 2.0), Vec3::new(6.0, 3.0, 2.0), Vec3::new(6.0, 9.0, 2.0), Vec3::new(-6.0, 9.0, 2.0)];
    let pane = quad(&mut r, corners, None, Shading::Glossy(glass), BlendMode::AlphaBlend);
    let green = texture(&mut r, [0, 230, 0, 255]);
    let corners =
        [Vec3::new(-8.0, 12.0, 2.2), Vec3::new(8.0, 12.0, 2.2), Vec3::new(8.0, 12.0, 8.0), Vec3::new(-8.0, 12.0, 8.0)];
    let wall = quad(&mut r, corners, Some(green), Shading::Prelit, BlendMode::Opaque);
    r.set_render_experiments(RenderExperiments {
        ray_car_reflections: true,
        paint_response: false,
        bounce_light: true,
        diffuse_bounces: 2,
        diffuse_cache: false,
        ..Default::default()
    });
    r.render(&frame(Vec3::new(0.0, -6.0, 2.0), Vec3::Z, 0.0), &[mirror, pane, wall]).unwrap();
    let seen = centre_rgb(&r.read_output().unwrap().unwrap());
    assert!(seen.y > seen.x + 60.0 && seen.y > seen.z + 60.0, "the wall behind the pane must show: {seen}");
}

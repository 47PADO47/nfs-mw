//! A thin film can reflect off-camera lamp lenses before puddles form.
use super::*;

#[test]
#[ignore = "requires a GPU"]
fn saturated_asphalt_reflects_sky_between_pools_and_preserves_masked_regions() {
    let _gpu = test_support::serial();
    let mut r = Renderer::headless((65, 65), test_support::options()).unwrap();
    let black = upload(&mut r, [0, 0, 0, 255]);
    let normal = upload(&mut r, [128, 128, 255, 255]);
    let sky = upload(&mut r, [180, 190, 210, 255]);
    let mut f = frame();
    f.camera_position = Vec3::new(0.0, -6.0, 2.0);
    let mut sample = |mask, sheen, dampness| {
        let specular = upload(&mut r, [mask; 4]);
        let road = r
            .create_normal_material(&NormalMaterialDesc {
                model: NormalModel::Reflective,
                diffuse: black,
                normal,
                specular,
                reflection: Some(sky),
                roughness: Some(0.86),
                uv_offset: [0.0; 2],
                surface: RoadSurface::Asphalt,
                road: Default::default(),
            })
            .unwrap();
        let mesh = quad(&mut r, [-1.0, -1.0, 1.0, 1.0], [255; 4], black, Shading::WorldNormal(road));
        r.set_surface_water(SurfaceWater { dampness, ..Default::default() });
        r.set_render_experiments(RenderExperiments {
            original_world_materials: true,
            enhanced_wet_surfaces: true,
            road_drainage: true,
            wet_sheen: sheen,
            wet_light_strength: 1.0,
            ..Default::default()
        });
        r.render(&f, &[Instance::new(mesh, Mat4::IDENTITY)]).unwrap();
        r.read_output().unwrap().unwrap().pixel(32, 32).unwrap()[2]
    };
    assert_eq!(sample(0, 1.0, 1.0), 0);
    assert_eq!(sample(32, 0.0, 0.0), sample(32, 1.0, 0.0));
    let matte = sample(32, 0.0, 1.0);
    let wet = sample(32, 0.5, 1.0);
    assert!(wet > matte.saturating_add(12), "continuous film {wet}, matte {matte}");
    assert!(sample(32, 1.0, 1.0) > wet);
}

#[test]
#[ignore = "requires a GPU"]
fn night_lamp_streak_follows_the_view_and_respects_the_wet_light_control() {
    let _gpu = test_support::serial();
    let mut r = Renderer::headless((129, 129), test_support::options()).unwrap();
    let black = upload(&mut r, [0, 0, 0, 255]);
    let normal = upload(&mut r, [128, 128, 255, 255]);
    let specular = upload(&mut r, [255; 4]);
    let road = r
        .create_normal_material(&NormalMaterialDesc {
            model: NormalModel::Reflective,
            diffuse: black,
            normal,
            specular,
            reflection: None,
            roughness: Some(0.86),
            uv_offset: [0.0; 2],
            surface: RoadSurface::Asphalt,
            road: Default::default(),
        })
        .unwrap();
    let mesh = quad(&mut r, [-30.0, -30.0, 30.0, 30.0], [255; 4], black, Shading::WorldNormal(road));
    r.set_local_lights(&[LocalLight {
        position: [0.0, 15.0, 8.0],
        direction: [0.0, 0.0, -1.0],
        range: 48.0,
        outer_cos: 0.1,
        inner_cos: 0.7,
        color: [3.0, 0.0, 0.0],
        upper_plane: None,
        casts_shadow: false,
        shadow_exclude: None,
    }]);
    let mut f = frame();
    // The wet light slider also boosts bright sky texels. Isolate the red emitter.
    f.surface_light.as_mut().unwrap().reflection_scale = 0.0;
    f.camera_position = Vec3::new(0.0, -10.0, 3.0);
    f.view = glam::camera::rh::view::look_at_mat4(f.camera_position, Vec3::ZERO, Vec3::Z);
    f.projection = Projection::PerspectiveInfiniteReverse { fov_y: 1.0, aspect: 1.0, near: 0.1 };
    r.set_night_blend(Some(1.0));
    let mut draw = |dampness, pooling, road_drainage, wet_light_strength| {
        r.set_surface_water(SurfaceWater { dampness, pooling, ..Default::default() });
        r.set_render_experiments(RenderExperiments {
            original_world_materials: true,
            enhanced_wet_surfaces: true,
            local_shadow_count: 0,
            local_specular_strength: 0.22,
            puddle_coverage: 1.0,
            road_drainage,
            wet_light_strength,
            ..Default::default()
        });
        r.render(&f, &[Instance::new(mesh, Mat4::IDENTITY)]).unwrap();
        r.read_output().unwrap().unwrap()
    };
    assert!(draw(0.0, 0.0, true, 1.3) == draw(0.0, 0.0, false, 1.3), "dry asphalt stays dry");
    let off = draw(1.0, 0.0, true, 0.0);
    let plain = draw(1.0, 0.0, false, 1.3);
    let streak = draw(1.0, 0.0, true, 1.3);
    let brighter = |x, y| {
        let rgb = streak.pixel(x, y).unwrap();
        let base = off.pixel(x, y).unwrap();
        assert_eq!(rgb[1..3], base[1..3], "red lamp preserves the other channels");
        rgb[0] > base[0].saturating_add(12)
    };
    let length = (0..129).filter(|&y| brighter(64, y)).count();
    let width = (0..129).filter(|&x| brighter(x, 64)).count();
    let original =
        (0..129).filter(|&y| plain.pixel(64, y).unwrap()[0] > off.pixel(64, y).unwrap()[0].saturating_add(12)).count();
    assert!(length > width && length > original, "streak {length}x{width}, plain length {original}");
    assert!(draw(1.0, 0.0, true, 1.3) == streak, "no frame-dependent shimmer");

    // Isolate the reflected red lamp on the centre column of each surface.
    // The mirror of the bulb across z = 0.5 projects near row 75.
    let pool = draw(1.0, 1.0, true, 1.3);
    let pool_off = draw(1.0, 1.0, true, 0.0);
    let film_red = |y| streak.pixel(64, y).unwrap()[0].saturating_sub(off.pixel(64, y).unwrap()[0]);
    let pool_red = |y| pool.pixel(64, y).unwrap()[0].saturating_sub(pool_off.pixel(64, y).unwrap()[0]);
    let peak = (0..129).max_by_key(|&y| pool_red(y)).unwrap();
    assert!((73..=77).contains(&peak), "mirrored lamp at row {peak}");
    let film_max = (0..129).map(film_red).max().unwrap();
    let pool_max = pool_red(peak);
    assert!(pool_max > film_max, "pool {pool_max}, film {film_max}");
    let film_span = (0..129).filter(|&y| film_red(y) > film_max / 2).count();
    let pool_span = (0..129).filter(|&y| pool_red(y) > pool_max / 2).count();
    assert!(pool_span < film_span, "pool width {pool_span}, film width {film_span}");
}

#[test]
#[ignore = "requires a GPU"]
fn light_strip_has_a_tight_pool_and_a_view_dependent_wet_return() {
    let _gpu = test_support::serial();
    let mut r = Renderer::headless((161, 161), test_support::options()).unwrap();
    let grey = upload(&mut r, [80, 80, 80, 255]);
    let flat = upload(&mut r, [128, 128, 255, 255]);
    let mask = upload(&mut r, [255; 4]);
    let road = r
        .create_normal_material(&NormalMaterialDesc {
            model: NormalModel::Reflective,
            diffuse: grey,
            normal: flat,
            specular: mask,
            reflection: None,
            roughness: Some(0.86),
            uv_offset: [0.0; 2],
            surface: RoadSurface::Asphalt,
            road: Default::default(),
        })
        .unwrap();
    let mesh = quad(&mut r, [-15.0, -15.0, 15.0, 15.0], [255; 4], grey, Shading::WorldNormal(road));
    let scene = [Instance::new(mesh, Mat4::IDENTITY)];
    let mut f = frame();
    f.surface_light.as_mut().unwrap().reflection_scale = 0.0;
    f.projection = Projection::PerspectiveInfiniteReverse { fov_y: 0.8, aspect: 1.0, near: 0.1 };
    r.set_night_blend(Some(1.0));
    r.set_render_experiments(RenderExperiments {
        original_world_materials: true,
        enhanced_wet_surfaces: true,
        road_drainage: true,
        local_shadow_count: 0,
        local_specular_strength: 0.35,
        wet_light_strength: 1.3,
        wet_sheen: 1.0,
        ..Default::default()
    });
    // Test quads sit at z=0.5. Sample the same receiver on every draw.
    let at = Vec3::Z * 0.5;
    let eye = Vec3::new(0.0, -6.0, 1.7);
    let mut draw = |dampness: f32, y: f32, flux: f32, diffused: bool| {
        f.camera_position = eye;
        f.view = glam::camera::rh::view::look_at_mat4(eye, at, Vec3::Z);
        r.set_local_lights(&[]);
        if flux > 0.0 {
            r.set_light_strips(&[blackbox_gfx::LightStrip {
                center: [0.0, y, 0.7],
                axis: Vec3::X.to_array(),
                up: Vec3::Z.to_array(),
                half_length: 0.8,
                diffused,
                range: 1.65,
                color: [flux, 0.0, 0.0],
            }]);
        }
        r.set_surface_water(SurfaceWater { dampness, ..Default::default() });
        r.render(&f, &scene).unwrap();
        r.read_output().unwrap().unwrap().pixel(80, 80).unwrap()
    };
    // A red tube has a pale center and a saturated fringe. A diffuser
    // spreads the color without projecting that bright line.
    let clear = draw(0.0, 0.0, 2.0, false);
    let soft = draw(0.0, 0.0, 2.0, true);
    assert!(clear[1] > soft[1].saturating_add(35));
    assert!(clear[1] > draw(0.0, 0.18, 2.0, false)[1].saturating_add(35));
    let middle = draw(0.0, 0.35, 2.0, true)[0];
    let fringe = draw(0.0, 0.52, 2.0, true)[0];
    let mut sample = |wet, distance, flux| draw(wet, distance, flux, false)[0];
    let dark = sample(0.0, 0.0, 0.0);
    assert!(soft[0] > middle && middle > fringe && fringe > dark);
    for flux in [1.0, 2.0, 3.3] {
        let core = sample(0.0, 0.0, flux);
        let near = sample(0.0, 0.14, flux);
        assert!(core > near.saturating_add(20), "core {flux} {core} {near}");
        let edge = sample(0.0, 0.35, flux);
        assert!(near > edge && edge > dark && edge - dark < (near - dark) / 2, "dry {flux} {near} {edge} {dark}");
        assert_eq!(sample(0.0, 0.52, flux), dark);
    }
    let wet = sample(1.0, 0.85, 0.0);
    let toward = sample(1.0, 0.85, 2.0);
    let away = sample(1.0, -0.85, 2.0);
    assert!(toward > wet.saturating_add(4) && away == wet, "wet {toward} {away} {wet}");
    assert_eq!(sample(1.0, 1.7, 2.0), wet);
}

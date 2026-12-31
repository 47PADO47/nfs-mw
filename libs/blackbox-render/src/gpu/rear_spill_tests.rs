use super::*;

// Look down on the receiver. The rear axis is +X, and one metre spans about 30 pixels.
#[test]
#[ignore = "requires GPU"]
fn rear_spill_fades_under_the_bumper_without_removing_the_blue_night_fill() {
    let _gpu = test_support::serial();
    let mut r = test_support::headless((192, 192)).unwrap();
    let flat = upload(&mut r, [128, 128, 255, 255]);
    let mask = upload(&mut r, [255; 4]);
    let mut f = frame();
    f.surface_light.as_mut().unwrap().ambient = [0.24, 0.26, 0.38];
    f.camera_position = Vec3::new(0.0, 0.0, 7.0);
    f.view = glam::camera::rh::view::look_at_mat4(f.camera_position, Vec3::ZERO, Vec3::Y);
    f.projection = Projection::PerspectiveInfiniteReverse { fov_y: 0.9, aspect: 1.0, near: 0.1 };
    r.set_render_experiments(RenderExperiments {
        original_world_materials: true,
        enhanced_wet_surfaces: true,
        local_shadow_count: 0,
        // A top-down mirror image peaks directly under the bulb. Sample just the diffuse pool here.
        local_specular_strength: 0.0,
        ..Default::default()
    });
    r.set_night_blend(Some(1.0));
    let lamp = LocalLight {
        position: [0.0, 0.0, 1.2],
        direction: Vec3::X.to_array(),
        range: 5.0,
        outer_cos: 0.15,
        inner_cos: 0.72,
        color: [0.325, 0.325 * 0.045, 0.325 * 0.008],
        upper_plane: None,
        casts_shadow: false,
        shadow_exclude: None,
    };
    for grey in [90, 210] {
        let albedo = upload(&mut r, [grey, grey, grey, 255]);
        let mat = material(&mut r, [albedo, flat, mask], None);
        let mesh = quad(&mut r, [-8., -8., 8., 8.], [255; 4], albedo, Shading::WorldNormal(mat));
        let scene = [Instance::new(mesh, Mat4::IDENTITY)];
        for dampness in [0.0, 1.0] {
            r.set_surface_water(SurfaceWater { dampness, ..Default::default() });
            let render = |r: &mut Renderer| r.capture(192, 192, &f, &scene).unwrap();
            r.set_local_lights(&[]);
            let unlit = render(&mut r);
            let invalid = LocalLight { range: 0.0, ..lamp };
            r.set_local_light_runs(&[invalid, lamp], blackbox_gfx::LightRuns { tails: 1..2, ..Default::default() });
            let lit = render(&mut r);
            let offset = |x: usize| (96 * 192 + x) * 4;
            let gain = |x| i32::from(lit[offset(x)]) - i32::from(unlit[offset(x)]);
            assert_eq!(gain(60), 0, "the chassis side stays dark");
            let profile = [60, 83, 96, 108, 119, 130, 178].map(gain);
            assert!(gain(96) > 0 && gain(96) < gain(119), "bumper fade at {grey} {dampness}: {profile:?}");
            assert!(gain(119) > gain(178), "the far side fades away");
            for x in 60..179 {
                for c in 0..3 {
                    let i = offset(x) + c;
                    assert!(lit[i] >= unlit[i], "ambient channel {c} at {grey} {dampness} {x}");
                }
            }
            let high = LocalLight { position: [0.0, 0.0, 1.65], ..lamp };
            r.set_local_light_runs(&[high], blackbox_gfx::LightRuns { tails: 0..1, ..Default::default() });
            let suv = render(&mut r);
            assert!(suv[offset(87)] > lit[offset(87)], "higher lamps should reach under the bumper");
            r.set_local_lights(&[lamp]);
            let ordinary = render(&mut r);
            assert_eq!(ordinary[offset(96)], unlit[offset(96)], "ordinary cones regain their angular cutoff");
        }
    }
}

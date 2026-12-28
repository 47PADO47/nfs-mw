use super::super::fit::{Fit, fit_with_grid};
use super::*;

fn view(eye: Vec3, target: Vec3) -> FrameParams {
    FrameParams {
        view: glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Z),
        projection: Projection::PerspectiveInfiniteReverse { fov_y: 1.1, aspect: 1.8, near: 0.1 },
        camera_position: eye,
        light_dir: -Vec3::new(0.6, -0.5, 0.35).normalize(),
        clear_color: [0.0; 3],
        fog: None,
        scattering: None,
        surface_light: None,
        camera_cut: false,
        shadow_tuning: None,
    }
}

fn settings() -> RenderExperiments {
    RenderExperiments { sun_shadows: true, far_shadows: true, wide_shadow_detail: true, ..Default::default() }
}

fn fitted(frame: &FrameParams) -> Fit {
    fit_with_grid(frame, settings(), &[], &mut Default::default(), false).unwrap()
}

/// A repeatable value in [0, 1).
fn next(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*state >> 8) as f32 / (1u32 << 24) as f32
}

#[test]
fn every_caster_that_shadows_a_visible_point_is_kept() {
    let mut state = 11;
    for (eye, target) in [
        (Vec3::new(120.0, -40.0, 8.0), Vec3::new(160.0, -10.0, 6.0)),
        (Vec3::new(-900.0, 2100.0, 150.0), Vec3::new(-940.0, 2050.0, 170.0)),
        (Vec3::new(5.0, 5.0, 60.0), Vec3::new(8.0, 5.0, 0.0)),
    ] {
        let frame = view(eye, target);
        let fit = fitted(&frame);
        let across = tangents(&frame).unwrap();
        let inverse = frame.view.inverse();
        for cascade in 0..CULLED {
            let matrix = Mat4::from_cols_array(&fit.params.matrices[cascade]);
            let slice = Slice::new(&frame, matrix, &fit.params, cascade).unwrap();
            let start = [0.0, fit.params.splits[0] * OVERLAP][cascade];
            for _ in 0..2000 {
                let depth = start + (fit.params.splits[cascade] - start) * next(&mut state);
                let across = across * Vec2::new(next(&mut state) * 2.0 - 1.0, next(&mut state) * 2.0 - 1.0);
                let receiver = inverse.transform_point3(across.extend(-1.0) * depth);
                // A caster somewhere between the point and the light, touching the ray with its rim.
                let radius = 0.2 + 12.0 * next(&mut state);
                let beside = frame.light_dir.any_orthonormal_vector() * radius * 0.99;
                let caster = receiver - frame.light_dir * (400.0 * next(&mut state)) + beside;
                assert!(slice.reaches(caster, radius), "cascade {cascade}: {receiver} shadowed from {caster}");
            }
        }
    }
}

#[test]
fn casters_beside_and_behind_the_view_are_left_out() {
    let frame = view(Vec3::new(0.0, 0.0, 2.0), Vec3::new(10.0, 0.0, 2.0));
    let fit = fitted(&frame);
    let matrix = Mat4::from_cols_array(&fit.params.matrices[1]);
    let slice = Slice::new(&frame, matrix, &fit.params, 1).unwrap();
    assert!(!slice.reaches(Vec3::new(-20.0, 0.0, 2.0), 3.0), "behind the camera");
    assert!(!slice.reaches(Vec3::new(20.0, -60.0, 2.0), 3.0), "beside the view");
    assert!(slice.reaches(Vec3::new(50.0, 0.0, 2.0), 3.0), "in the view");
    assert!(slice.reaches(Vec3::new(50.0, 0.0, 2.0) - frame.light_dir * 200.0, 3.0), "towards the light");
    assert!(Slice::new(&frame, matrix, &fit.params, 2).is_none(), "the third cascade keeps every caster");
}

#[test]
fn the_inner_cone_stays_inside_the_view() {
    let frame = view(Vec3::ZERO, Vec3::X);
    let across = tangents(&frame).unwrap();
    let cosine = inner_cone(&frame);
    for step in 0..64 {
        let (sin, cos) = (step as f32 * 0.1).sin_cos();
        let rim = Vec2::new(cos, sin) * (1.0 / cosine.powi(2) - 1.0).sqrt();
        assert!(rim.x.abs() <= across.x + 1e-4 && rim.y.abs() <= across.y + 1e-4);
    }
}

#[test]
fn only_plain_cascades_leave_casters_out() {
    assert!(culls(&settings(), 4));
    assert!(!culls(&settings(), 2), "the captures need a whole map behind the near two");
    assert!(!culls(&RenderExperiments { cached_shadows: true, ..settings() }, 4));
    let diagnostic = RenderExperiments { lighting_debug: blackbox_gfx::LightingDebug::Cascades, ..settings() };
    assert!(!culls(&diagnostic, 4));
}

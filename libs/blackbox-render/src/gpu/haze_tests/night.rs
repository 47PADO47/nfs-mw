//! Pass a fixture at highway speed with a dark background to isolate the fog.
use super::super::test_support;
use super::*;

#[test]
#[ignore = "needs a GPU"]
fn night_scattering_softens_the_pulse_when_passing_under_a_lamp() {
    let _gpu = test_support::serial();
    let mut renderer = test_support::headless((128, 128)).expect("GPU adapter");
    renderer.set_local_lights(&[blackbox_gfx::LocalLight {
        position: [35.0, 0.0, 4.0],
        range: 20.0,
        direction: [0.0, 0.0, -1.0],
        outer_cos: 0.2,
        inner_cos: 0.7,
        color: [5.0, 4.0, 3.0],
        upper_plane: None,
        casts_shadow: false,
        shadow_exclude: None,
    }]);
    let mut frame = FrameParams {
        view: Mat4::IDENTITY,
        projection: Projection::PerspectiveInfiniteReverse { fov_y: 1.0, aspect: 1.0, near: 0.1 },
        camera_position: Vec3::ZERO,
        light_dir: Vec3::X,
        clear_color: [0.0; 3],
        fog: None,
        scattering: None,
        surface_light: None,
        camera_cut: false,
        shadow_tuning: None,
    };
    let mut pass = |night_optics: f32| {
        renderer.set_effects(&EffectLayer { light_fog: [1.0, 1.0], night_optics, ..Default::default() });
        let mut samples = Vec::new();
        for x in 0..50 {
            frame.camera_cut = x == 0;
            frame.camera_position = Vec3::X * x as f32;
            frame.view =
                glam::camera::rh::view::look_at_mat4(frame.camera_position, frame.camera_position + Vec3::X, Vec3::Z);
            renderer.render(&frame, &[]).unwrap();
            let image = renderer.read_output().unwrap().unwrap();
            samples.push(image.pixel(64, 64).unwrap()[0]);
        }
        samples
    };
    let normal = pass(0.0);
    let night = pass(1.0);
    let jump = |v: &[u8]| v.windows(2).map(|p| p[0].abs_diff(p[1])).max().unwrap();
    assert!(normal[0] > 10 && normal[0].abs_diff(night[0]) <= 2, "retain haze ahead");
    assert!(night[35] < normal[35] / 2, "reduce the near-camera veil");
    assert!(jump(&night) < jump(&normal), "normal {normal:?}, night {night:?}");
}

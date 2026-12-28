//! Main-view solar glare must follow the source and disappear behind geometry.
use crate::gpu::test_support;
use blackbox_gfx::*;
use blackbox_gfx_testkit::mesh::{MeshBuilder, prelit};
use glam::{Mat4, Vec3};
#[test]
#[ignore = "needs a native GPU"]
fn source_occlusion_weather_and_disable_control_solar_glare() {
    let _gpu = test_support::serial();
    let Some(mut r) = test_support::headless((320, 200)) else { return };
    let texture = r.create_texture(&TextureDesc {
        label: "synthetic glare artwork",
        width: 1,
        height: 1,
        format: PixelFormat::Rgba8,
        mips: vec![&[255; 4]],
    });
    let sun = Vec3::new(0.0, 1.0, 0.25).normalize();
    let frame = FrameParams {
        view: glam::camera::rh::view::look_at_mat4(Vec3::ZERO, Vec3::Y, Vec3::Z),
        projection: Projection::PerspectiveInfiniteReverse { fov_y: 1.0, aspect: 1.6, near: 0.1 },
        camera_position: Vec3::ZERO,
        light_dir: -sun,
        clear_color: [0.0; 3],
        fog: None,
        scattering: None,
        surface_light: None,
        camera_cut: false,
        shadow_tuning: None,
    };
    let state = SunGlare {
        to_sun: None,
        layers: vec![SunGlareLayer { texture, radius: 0.15, brightness: 1.0, rotation: 0.0, centre: [0.5; 2] }],
        lens: 0.0,
        colour: [1.0; 3],
        strength: 1.0,
        weather_visibility: 1.0,
        angular_radius: 0.5,
    };
    r.set_sun_glare(Some(state.clone()));
    let visible = r.capture(320, 200, &frame, &[]).unwrap();
    let lit = |image: &[u8]| image.as_chunks::<4>().0.iter().filter(|p| p[0] > 20).count();
    assert!(lit(&visible) > 1000, "the sun artwork is visible");
    r.set_sun_glare(Some(SunGlare { weather_visibility: 0.0, ..state.clone() }));
    let clouded = r.capture(320, 200, &frame, &[]).unwrap();
    assert_eq!(lit(&clouded), 0, "overcast suppresses fallback glare");
    let middle = |image: &[u8]| {
        let (mut sum, mut x, mut y) = (0.0, 0.0, 0.0);
        for (i, p) in image.as_chunks::<4>().0.iter().enumerate() {
            let light = f64::from(p[0]);
            (sum, x, y) = (sum + light, x + light * (i % 320) as f64, y + light * (i / 320) as f64);
        }
        (x / sum, y / sum)
    };
    let sun_at = middle(&visible);
    r.set_sun_glare(Some(SunGlare { layers: Vec::new(), lens: 1.0, ..state.clone() }));
    let lens = middle(&r.capture(320, 200, &frame, &[]).unwrap());
    assert!((lens.0 - sun_at.0).abs() < 0.5 && (lens.1 - sun_at.1).abs() < 0.5, "{lens:?} is not {sun_at:?}");
    // A picture with its sun in the top left quarter moves right and down by a quarter of its size, 15 pixels of 60.
    let mut moved = state.clone();
    moved.layers[0].centre = [0.25; 2];
    r.set_sun_glare(Some(moved));
    let shifted = middle(&r.capture(320, 200, &frame, &[]).unwrap());
    assert!((shifted.0 - sun_at.0 - 15.0).abs() < 1.0 && (shifted.1 - sun_at.1 - 15.0).abs() < 1.0, "{shifted:?}");
    r.set_sun_glare(Some(state.clone()));
    let mut m = MeshBuilder::new();
    m.state(None, BlendMode::Opaque, Shading::Prelit);
    m.flat_quad(
        [Vec3::new(-0.4, 2.0, 0.1), Vec3::new(0.4, 2.0, 0.1), Vec3::new(0.4, 2.0, 0.9), Vec3::new(-0.4, 2.0, 0.9)],
        prelit([0.0; 3], 1.0),
    );
    let wall = Instance::new(m.finish().upload(&mut r, "small solar occluder"), Mat4::IDENTITY);
    let hidden = r.capture(320, 200, &frame, &[wall]).unwrap();
    assert_eq!(lit(&hidden), 0, "a small central blocker hides the whole optical glare, not just its middle");
    let restored = r.capture(320, 200, &frame, &[]).unwrap();
    assert_eq!(visible, restored, "no delayed glare history");
    r.set_sun_glare(None);
    assert_eq!(lit(&r.capture(320, 200, &frame, &[]).unwrap()), 0, "disable clears the effect");
    // At dusk in the full cycle the scene light already leans to the moon; the glare stays on the drawn sun.
    let moonlit = FrameParams { light_dir: -Vec3::new(1.0, 0.0, 0.5).normalize(), ..frame };
    r.set_sun_glare(Some(SunGlare { to_sun: Some(sun.to_array()), ..state.clone() }));
    assert_eq!(visible, r.capture(320, 200, &moonlit, &[]).unwrap(), "the glare follows the drawn sun");
    r.set_sun_glare(Some(SunGlare { to_sun: Some([0.0, 1.0, -0.1]), ..state }));
    assert_eq!(lit(&r.capture(320, 200, &frame, &[]).unwrap()), 0, "a set sun hides the glare");
}

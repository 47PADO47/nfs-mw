use super::*;
use crate::gpu::test_support;
use blackbox_gfx::{LocalLight, RenderBackend};
use blackbox_gfx_testkit::mesh::{MeshBuilder, prelit};
#[test]
#[ignore = "requires GPU"]
fn pavement_lens_returns_headlights_in_the_observation_direction() {
    use blackbox_gfx::{PixelFormat, TextureDesc};
    let _gpu = test_support::serial();
    let mut r = test_support::headless((240, 160)).expect("headlight GPU");
    let (frame, _, _) = super::tests::scene(&mut r);
    let tex = r.create_texture(&TextureDesc {
        label: "amber reflector",
        width: 1,
        height: 1,
        format: PixelFormat::Rgba8,
        mips: vec![&[185, 132, 36, 255]],
    });
    let mut mesh = MeshBuilder::new();
    mesh.state(Some(tex), BlendMode::Opaque, Shading::Prelit);
    mesh.flat_quad(
        [Vec3::new(-1., -1., 0.), Vec3::new(1., -1., 0.), Vec3::new(1., 1., 0.), Vec3::new(-1., 1., 0.)],
        prelit([0.14; 3], 1.),
    );
    let receiver = [Instance::new(mesh.finish().upload(&mut r, "reflector"), Mat4::IDENTITY)];
    let eye = frame.camera_position;
    let beam = LocalLight {
        position: eye.to_array(),
        range: 25.0,
        direction: (-eye.normalize()).to_array(),
        outer_cos: 0.6,
        inner_cos: 0.85,
        color: [0.6; 3],
        casts_shadow: false,
        shadow_exclude: None,
        upper_plane: Some(Vec3::Z.to_array().into()),
    };
    let capture = |r: &mut crate::Renderer| r.capture(240, 160, &frame, &receiver).unwrap();
    r.set_local_lights(&[]);
    let dark = capture(&mut r);
    r.set_local_lights(&[beam]);
    let diffuse = capture(&mut r);
    let side =
        LocalLight { position: [-3., -2., 4.], direction: Vec3::new(3., 2., -4.).normalize().to_array(), ..beam };
    r.set_local_lights(&[side]);
    let side_diffuse = capture(&mut r);
    r.set_texture_retroreflective(tex);
    assert_eq!(side_diffuse, capture(&mut r), "off-axis beam has only its diffuse response");
    r.set_local_lights(&[]);
    assert_eq!(dark, capture(&mut r), "no emission when unlit");
    r.set_local_lights(&[beam]);
    assert!(super::tests::dark_pixels(&capture(&mut r), &diffuse) > 40, "aligned headlight brightens the insert");
}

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

#[test]
#[ignore = "requires GPU"]
fn sign_sheeting_returns_only_aligned_player_beams_at_night() {
    use blackbox_gfx::{BeamCutoff, PixelFormat, Sheeting, TextureDesc, TextureVariation};
    let _gpu = test_support::serial();
    let mut r = test_support::headless((240, 160)).expect("headlight GPU");
    let (mut frame, _, _) = super::tests::scene(&mut r);
    let eye = Vec3::Z * 32.0;
    frame.camera_position = eye;
    frame.view = glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Y);
    let tex = r.create_texture(&TextureDesc {
        label: "green sign",
        width: 1,
        height: 1,
        format: PixelFormat::Rgba8,
        mips: vec![&[48, 180, 90, 255]],
    });
    let mut mesh = MeshBuilder::new();
    mesh.state(Some(tex), BlendMode::Opaque, Shading::Prelit);
    mesh.flat_quad(
        [Vec3::new(-4., -2., 0.), Vec3::new(4., -2., 0.), Vec3::new(4., 2., 0.), Vec3::new(-4., 2., 0.)],
        prelit([0.14; 3], 1.),
    );
    let receiver = [Instance::new(mesh.finish().upload(&mut r, "sign"), Mat4::IDENTITY)];
    let cutoff = BeamCutoff { normal: [0., 3.2, -0.24], asymmetric_projector: false, long_throw: true };
    let beam = LocalLight {
        position: eye.to_array(),
        range: 90.0,
        direction: Vec3::NEG_Z.to_array(),
        outer_cos: 0.6,
        inner_cos: 0.85,
        color: [1.0; 3],
        casts_shadow: false,
        shadow_exclude: None,
        upper_plane: Some(cutoff),
    };
    let mut capture = |night, lights: &[LocalLight], sheeting| {
        r.set_night_blend(Some(night));
        r.set_local_lights(lights);
        r.set_texture_variation(tex, TextureVariation { sheeting, ..Default::default() });
        r.capture(240, 160, &frame, &receiver).unwrap()
    };
    let traffic = LocalLight { upper_plane: Some(BeamCutoff { long_throw: false, ..cutoff }), ..beam };
    let side = LocalLight { position: [12., 0., 32.], ..beam };
    let near = LocalLight { position: [0., 0., 4.], ..beam };
    for (night, lights) in [(0., &[beam][..]), (1., &[]), (1., &[traffic]), (1., &[side]), (1., &[near])] {
        assert_eq!(capture(night, lights, Sheeting::None), capture(night, lights, Sheeting::Standard));
    }
    let centre = (80 * 240 + 120) * 4;
    let diffuse = capture(1., &[beam], Sheeting::None);
    let worn = capture(1., &[beam], Sheeting::Weathered);
    let bright = capture(1., &[beam], Sheeting::Standard);
    assert!(bright[centre + 1] > worn[centre + 1] && worn[centre + 1] > diffuse[centre + 1]);
    assert!(bright[centre + 1] > bright[centre] && bright[centre] > diffuse[centre]);
    // Keep the eye on the sign and dip the entire projector, as on a downhill approach to a gantry.
    let dip = Mat4::from_rotation_x(-0.36);
    let overhead = LocalLight {
        direction: dip.transform_vector3(Vec3::NEG_Z).to_array(),
        upper_plane: Some(BeamCutoff {
            normal: dip.transform_vector3(Vec3::from_array(cutoff.normal)).to_array(),
            ..cutoff
        }),
        ..beam
    };
    let high = capture(1., &[overhead], Sheeting::Standard);
    let plain = capture(1., &[overhead], Sheeting::None);
    assert!(high[centre + 1] > plain[centre + 1] + 8 && high[centre + 1] < bright[centre + 1]);
}

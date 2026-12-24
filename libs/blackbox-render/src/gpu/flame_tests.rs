//! End-to-end volume integration and clipping, using a synthetic constant lookup.
use blackbox_gfx::{
    BlendMode, EffectLayer, FlameVolume, FrameParams, Instance, PixelFormat, Projection, Shading, TextureDesc,
};
use blackbox_gfx_testkit::mesh::{MeshBuilder, prelit};
use glam::{Mat4, Quat, Vec3};

#[test]
#[ignore = "needs a GPU"]
fn flame_volumes_clip_at_opaque_surfaces_and_change_with_time() {
    let _gpu = super::test_support::serial();
    let mut renderer = super::test_support::headless((128, 128)).expect("GPU adapter");
    let pixels = [160, 80, 20, 255].repeat(4);
    let texture = renderer.create_texture(&TextureDesc {
        label: "synthetic flame lookup",
        width: 2,
        height: 2,
        format: PixelFormat::Rgba8,
        mips: vec![&pixels],
    });
    let volume = FlameVolume {
        texture,
        to_world: Mat4::from_scale_rotation_translation(
            Vec3::new(1.0, 2.0, 1.0),
            Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2),
            Vec3::new(4.0, 0.0, 0.0),
        ),
        time: 0.25,
        seed: 0.0,
        blue: true,
        intensity: 0.1,
        appearance: Default::default(),
    };
    let mut layer = EffectLayer::default();
    layer.flames.push(volume);
    let frame = FrameParams {
        view: glam::camera::rh::view::look_at_mat4(Vec3::ZERO, Vec3::X, Vec3::Z),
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
    let mut wall = MeshBuilder::new();
    wall.state(None, BlendMode::Opaque, Shading::Prelit);
    wall.cuboid(Vec3::new(-0.01, -2.0, -2.0), Vec3::new(0.01, 2.0, 2.0), prelit([0.0; 3], 1.0));
    let wall = wall.finish().upload(&mut renderer, "opaque flame blocker");
    // A black edge across the background gives the last transparent gas
    // something to refract independently of its emission.
    let mut edge = MeshBuilder::new();
    edge.state(None, BlendMode::Opaque, Shading::Prelit);
    edge.cuboid(Vec3::new(6.0, 0.0, -2.0), Vec3::new(6.1, 2.0, 2.0), prelit([0.0; 3], 1.0));
    let edge = edge.finish().upload(&mut renderer, "refracted edge");
    let mut shot = |frame: &FrameParams, layer: &EffectLayer, x: Option<f32>| {
        let instances: Vec<_> =
            x.map(|x| Instance::new(wall, Mat4::from_translation(Vec3::X * x))).into_iter().collect();
        renderer.set_effects(layer);
        renderer.render(frame, &instances).unwrap();
        renderer.read_output().unwrap().unwrap()
    };
    let energy =
        |image: &blackbox_gfx::RgbaImage| image.rgba.as_chunks::<4>().0.iter().map(|p| u64::from(p[2])).sum::<u64>();
    let full = shot(&frame, &layer, None);
    let partial = shot(&frame, &layer, Some(3.3));
    let hidden = shot(&frame, &layer, Some(2.5));
    assert!(energy(&full) > 1000, "the axial view must draw the volume");
    assert!(
        energy(&partial) > 0 && energy(&partial) < energy(&full),
        "a surface inside the volume clips its far samples"
    );
    assert_eq!(energy(&hidden), 0, "an opaque foreground surface hides the whole volume");
    layer.flames[0].time += 0.5;
    let later = shot(&frame, &layer, None);
    assert_ne!(full.rgba, later.rgba, "advected turbulence must animate");
    let mut side = frame;
    side.camera_position = Vec3::new(4.0, -3.0, 0.0);
    side.view = glam::camera::rh::view::look_at_mat4(side.camera_position, Vec3::new(4.0, 0.0, 0.0), Vec3::Z);
    assert!(energy(&shot(&side, &layer, None)) > 1000, "the side view must retain volume");
    let regular = energy(&shot(&frame, &layer, None));
    layer.flames[0].to_world *= Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
    let reflected = energy(&shot(&frame, &layer, None));
    assert!(regular.abs_diff(reflected) < regular / 20, "reflected source markers must retain the same flame");
    let mut inside = frame;
    inside.camera_position = layer.flames[0].to_world.transform_point3(Vec3::new(0.0, -0.45, 0.0));
    inside.view =
        glam::camera::rh::view::look_at_mat4(inside.camera_position, inside.camera_position + Vec3::X, Vec3::Z);
    assert!(energy(&shot(&inside, &layer, None)) > 0, "a camera inside a reflected volume must still see it");
    layer.flames[0].appearance.root_color = [0.0, 1.0, 0.0, 1.0];
    layer.flames[0].appearance.tail_color = [0.0, 1.0, 0.0, 1.0];
    layer.flames[0].appearance.bend = Vec3::X * 0.08;
    layer.flames[0].appearance.density = 1.4;
    let custom = shot(&frame, &layer, None);
    let channels = |channel| custom.rgba.as_chunks::<4>().0.iter().map(|p| u64::from(p[channel])).sum::<u64>();
    assert!(channels(1) > 1000, "custom green tint must reach the GPU");
    assert_eq!(channels(0) + channels(2), 0, "tint changes must not retain the original palette");
    assert_ne!(full.rgba, custom.rgba);
    layer.flames[0].appearance.root_color = [0.0, 0.0, 1.0, 1.0];
    layer.flames[0].appearance.tail_color = [0.0, 0.0, 1.0, 1.0];
    let blue = shot(&frame, &layer, None);
    let blue_energy = energy(&blue);
    assert!(
        blue_energy > channels(1) * 9 / 10 && blue_energy < channels(1) * 11 / 10,
        "equally bright custom hues must not inherit missing channels from the warm source texture"
    );
    let daylight = FrameParams { clear_color: [0.75; 3], ..frame };
    let background = shot(&daylight, &EffectLayer::default(), None);
    layer.flames[0].intensity = 1.0;
    let lit = shot(&daylight, &layer, None);
    assert!(
        lit.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(background.rgba.as_chunks::<4>().0)
            .any(|(jet, plain)| { jet[0] < plain[0] && jet[2] > plain[2] && jet[3] == plain[3] }),
        "blue gas must attenuate the bright background while emitting blue and preserving alpha"
    );
    layer.flames[0].intensity = 0.0;
    assert_eq!(shot(&daylight, &layer, None).rgba, background.rgba, "no dark patch with zero brightness");
    layer.flames[0].intensity = 1.0;
    layer.flames[0].appearance.billow = Some(blackbox_gfx::FlameBillow { origin: Vec3::X * 3.0, phase: 0.90 });
    assert_eq!(
        shot(&frame, &layer, None).rgba,
        shot(&frame, &EffectLayer::default(), None).rgba,
        "cooled gas emits no light"
    );
    let mut gas_and_ball = layer.clone();
    let ball = blackbox_gfx::Fireball {
        nozzle: Vec3::new(4.0, 0.0, 0.0),
        control: Vec3::Y * 0.5,
        tip: Vec3::new(0.6, 0.8, 0.0),
        rise: 0.0,
        tips: [1.0, 0.5, 0.2],
        nozzle_radius: 0.05,
        radius: 0.4,
        front: 1.5,
        back: -1.0,
        core: 1.0,
        glow: 1.0,
        erratic: 1.0,
    };
    let volume = &mut gas_and_ball.flames[0];
    volume.to_world = ball.bounds();
    volume.appearance.billow = None;
    volume.appearance.fireball = Some(ball);
    let burning = shot(&frame, &gas_and_ball, None);
    assert!(energy(&burning) > 1000, "the fireball must be drawn");
    assert_eq!(energy(&shot(&frame, &gas_and_ball, Some(2.5))), 0, "and hidden by an opaque surface before it");
    let mut neighbours = gas_and_ball.clone();
    let mut other = neighbours.flames[0].clone();
    let beside = blackbox_gfx::Fireball { nozzle: ball.nozzle + Vec3::new(-0.3, 0.15, 0.0), ..ball };
    other.seed += 7.17;
    other.to_world = beside.bounds();
    other.appearance.fireball = Some(beside);
    neighbours.flames.push(other);
    let both = shot(&frame, &neighbours, None);
    // The hue may shift between two colours of gas, so compare the strongest channel.
    let level = |p: &[u8; 4]| p[0].max(p[1]).max(p[2]);
    let darker = |(both, one): (&[u8; 4], &[u8; 4])| level(both) + 1 < level(one);
    let pixels = both.rgba.as_chunks::<4>().0.iter().zip(burning.rgba.as_chunks::<4>().0);
    assert_eq!(
        pixels.filter(|p| darker(*p)).count(),
        0,
        "neighbouring streams add up, without an outline between them"
    );
    neighbours.flames.swap(0, 1);
    assert_eq!(both.rgba, shot(&frame, &neighbours, None).rgba, "in any order");
    gas_and_ball.flames[0].time += 0.1;
    assert_ne!(burning.rgba, shot(&frame, &gas_and_ball, None).rgba, "it must roll");
    gas_and_ball.flames[0].appearance.fireball = Some(blackbox_gfx::Fireball { back: 1.5, ..ball });
    assert_eq!(energy(&shot(&frame, &gas_and_ball, None)), 0, "nothing is left once the last gas has gone");
    let gas = layer.flames.pop().unwrap();
    assert_eq!(energy(&shot(&frame, &layer, None)), 0, "clearing must remove uploaded volumes");
    let mut edge_image = |layer: &EffectLayer| {
        renderer.set_effects(layer);
        renderer.render(&daylight, &[Instance::new(edge, Mat4::IDENTITY)]).unwrap();
        renderer.read_output().unwrap().unwrap().rgba
    };
    let still = edge_image(&layer);
    layer.flames.push(gas);
    assert!(edge_image(&layer) != still, "cooled gas should bend background detail");
    layer.flames[0].appearance.turbulence = 0.0;
    assert!(edge_image(&layer) == still, "disabling turbulence restores the unwarped scene");
}

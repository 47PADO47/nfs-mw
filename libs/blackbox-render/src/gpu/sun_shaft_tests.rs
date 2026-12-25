//! Sun shafts: light shows where it breaks through shade; open air and air of unknown shade add nothing.
use blackbox_gfx::{
    BlendMode, EffectLayer, FrameParams, Instance, Projection, RenderBackend, RenderExperiments, RgbaImage, Shading,
};
use blackbox_gfx_testkit::mesh::{MeshBuilder, prelit};
use glam::{Mat4, Vec3};

const SIZE: (u32, u32) = (160, 90);

/// A level view along +X under light travelling along `light`.
fn frame(light: Vec3) -> FrameParams {
    FrameParams {
        view: glam::camera::rh::view::look_at_mat4(Vec3::ZERO, Vec3::X, Vec3::Z),
        projection: Projection::PerspectiveInfiniteReverse { fov_y: 0.6, aspect: 16.0 / 9.0, near: 0.1 },
        camera_position: Vec3::ZERO,
        light_dir: light.normalize(),
        clear_color: [0.0; 3],
        fog: None,
        scattering: None,
        surface_light: None,
        camera_cut: true,
        shadow_tuning: None,
    }
}

fn experiments() -> RenderExperiments {
    RenderExperiments { sun_shafts: true, sun_shadows: true, local_light_fog_count: 0, ..Default::default() }
}

/// Black ground in the lower half of the picture.
const GROUND: (Vec3, Vec3) = (Vec3::new(-60.0, -400.0, -13.0), Vec3::new(700.0, 400.0, -12.0));

/// The view under `light`, with black boxes (corner, corner) in it.
fn picture(experiments: RenderExperiments, light: Vec3, boxes: &[(Vec3, Vec3)]) -> RgbaImage {
    draw(&mut renderer(experiments), &frame(light), boxes)
}

fn renderer(experiments: RenderExperiments) -> super::Renderer {
    let mut renderer = super::test_support::headless(SIZE).expect("GPU adapter");
    renderer.set_render_experiments(experiments);
    renderer.set_effects(&EffectLayer::default());
    renderer
}

fn draw(renderer: &mut super::Renderer, frame: &FrameParams, boxes: &[(Vec3, Vec3)]) -> RgbaImage {
    let mut instances = Vec::new();
    for (low, high) in boxes.iter().chain([&GROUND]) {
        let mut mesh = MeshBuilder::new();
        mesh.state(None, BlendMode::Opaque, Shading::Prelit);
        mesh.cuboid(*low, *high, prelit([0.0; 3], 1.0));
        instances.push(Instance::new(mesh.finish().upload(renderer, "shaft blocker"), Mat4::IDENTITY));
    }
    renderer.render(frame, &instances).unwrap();
    renderer.read_output().unwrap().unwrap()
}

/// Mean brightness of the ground in the columns `from..to` (0 to 1 across the picture).
fn brightness(image: &RgbaImage, from: f32, to: f32) -> f32 {
    let columns = (from * SIZE.0 as f32) as usize..(to * SIZE.0 as f32) as usize;
    let rows = image.rgba.as_chunks::<4>().0.as_chunks::<{ SIZE.0 as usize }>().0.iter();
    let rows = rows.skip(SIZE.1 as usize / 2);
    let values: Vec<f32> = rows.flat_map(|row| row[columns.clone()].iter().map(|p| f32::from(p[0]))).collect();
    values.iter().sum::<f32>() / values.len() as f32
}

const TOWARDS_EYE: Vec3 = Vec3::new(-1.0, 0.0, -0.5);

/// Roofs over everything but a strip to the left of the view, above the picture. The sun stands ahead, so the light of
/// the strip stays on that side.
fn gap() -> [(Vec3, Vec3); 2] {
    let roof = |from: f32, to: f32| (Vec3::new(-60.0, from, 60.0), Vec3::new(700.0, to, 61.0));
    [roof(-400.0, 6.0), roof(9.0, 400.0)]
}

/// Mean brightness of the side the gap is on.
fn left(image: &RgbaImage) -> f32 {
    brightness(image, 0.0, 0.3)
}

#[test]
#[ignore = "needs a GPU"]
fn a_gap_in_a_roof_shows_as_a_shaft_on_its_own_side() {
    let _gpu = super::test_support::serial();
    let image = picture(experiments(), TOWARDS_EYE, &gap());
    let (left, right) = (left(&image), brightness(&image, 0.7, 1.0));
    assert!(left > 4.0 && left > 3.0 * right, "left {left}, right {right}");
}

#[test]
#[ignore = "needs a GPU"]
fn open_air_and_unknown_shade_add_nothing() {
    let _gpu = super::test_support::serial();
    let side = |experiments, boxes: &[_]| left(&picture(experiments, TOWARDS_EYE, boxes));
    let open = side(experiments(), &[]);
    assert!(open < 1.0, "open air is as bright as the sky already: {open}");
    let off = RenderExperiments { sun_shafts: false, ..experiments() };
    assert_eq!(side(off, &gap()), 0.0, "switched off");
    let unknown = RenderExperiments { sun_shadows: false, ..experiments() };
    assert_eq!(side(unknown, &gap()), 0.0, "no shadow maps tell where the sun reaches");
}

#[test]
#[ignore = "needs a GPU"]
fn a_shaft_shows_no_sampling_pattern_along_its_length() {
    let _gpu = super::test_support::serial();
    let image = picture(experiments(), TOWARDS_EYE, &gap());
    let pixels = image.rgba.as_chunks::<4>().0;
    let at = |x: usize, y: usize| i32::from(pixels[y * SIZE.0 as usize + x][0]);
    // Alternating rows bend; the smooth rise towards the horizon does not.
    for y in 60..85 {
        for x in 4..48 {
            let bend = (at(x, y - 1) - 2 * at(x, y) + at(x, y + 1)).abs();
            assert!(bend <= 4, "a bend of {bend} at {x}, {y}");
        }
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_shaft_fades_when_its_gap_closes_and_ends_at_a_camera_cut() {
    let _gpu = super::test_support::serial();
    let mut renderer = renderer(experiments());
    let cut = frame(TOWARDS_EYE);
    let next = FrameParams { camera_cut: false, ..cut };
    let closed = [(Vec3::new(-60.0, -400.0, 60.0), Vec3::new(700.0, 400.0, 61.0))];
    draw(&mut renderer, &cut, &gap());
    let fading = left(&draw(&mut renderer, &next, &closed));
    assert!(fading > 2.0, "the shaft blinked out: {fading}");
    let gone = left(&draw(&mut renderer, &cut, &closed));
    assert!(gone < 1.0, "the shaft outlived a cut: {gone}");
}

/// Mean change of the ground from one frame to the next while the camera moves half a metre a frame, about 110 km/h,
/// under a slatted roof.
fn flicker(camera_cut: bool) -> f32 {
    let slats: Vec<(Vec3, Vec3)> = (-5..40)
        .map(|i| 4.0 * i as f32)
        .map(|x| (Vec3::new(x, -200.0, 12.0), Vec3::new(x + 2.0, 200.0, 13.0)))
        .collect();
    let mut renderer = renderer(RenderExperiments { sun_shaft_strength: 3.0, ..experiments() });
    let pictures: Vec<RgbaImage> = (0..16)
        .map(|step| {
            let eye = Vec3::X * (0.5 * step as f32);
            let view = glam::camera::rh::view::look_at_mat4(eye, eye + Vec3::X, Vec3::Z);
            let frame = FrameParams { view, camera_position: eye, camera_cut, ..frame(TOWARDS_EYE) };
            draw(&mut renderer, &frame, &slats)
        })
        .collect();
    let ground = SIZE.0 as usize * SIZE.1 as usize / 2;
    let changes = pictures[8..].windows(2).map(|pair| {
        let [before, after] = [&pair[0], &pair[1]].map(|image| &image.rgba.as_chunks::<4>().0[ground..]);
        let sum: u64 = before.iter().zip(after).map(|(a, b)| u64::from(a[0].abs_diff(b[0]))).sum();
        sum as f32 / ground as f32
    });
    changes.sum::<f32>() / 7.0
}

#[test]
#[ignore = "needs a GPU"]
fn shafts_do_not_flicker_at_speed() {
    let _gpu = super::test_support::serial();
    let (raw, faded) = (flicker(true), flicker(false));
    println!("change per frame: {raw} without history, {faded} with it");
    assert!(raw > 0.5 && faded < 0.5 * raw, "without history {raw}, with it {faded}");
}

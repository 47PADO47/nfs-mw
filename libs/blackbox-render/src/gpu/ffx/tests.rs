//! FSR 4 on a real Radeon. AMD's DLLs and DXC have to be next to the test program, as they are next to the game: the
//! folder is in the "Running unittests" line of cargo. Without them, or on another card, the tests skip. Run with
//! `cargo test -p blackbox-render --lib ffx -- --ignored --nocapture --test-threads=1`.
use blackbox_gfx::{GraphicsSettings, RenderBackend, RgbaImage, UpscaleQuality, Upscaler};
use blackbox_gfx_testkit::camera::Camera;
use blackbox_gfx_testkit::{Mask, SceneId, compare};
use glam::Vec3;

use crate::gpu::test_support;
use crate::{Backend, Renderer, RendererOptions};

const SIZE: (u32, u32) = (640, 360);

fn headless() -> Option<Renderer> {
    let options = RendererOptions { backend: Backend::Dx12, vsync: false, ..Default::default() };
    let renderer = Renderer::headless(SIZE, options).ok()?;
    if !renderer.capabilities().upscalers.contains(Upscaler::Fsr4) {
        eprintln!("skipping: no FSR 4 here");
        return None;
    }
    Some(renderer)
}

fn settings(upscaler: Upscaler, quality: UpscaleQuality) -> GraphicsSettings {
    // The temporal upscalers take the render size from the quality, the others from the scale.
    let render_scale = if upscaler == Upscaler::Bilinear { quality.render_scale() } else { 1.0 };
    GraphicsSettings { upscaler, upscale_quality: quality, render_scale, ..GraphicsSettings::default() }
}

/// The last of `frames` pictures of a camera that slides sideways by `step` metres each.
fn slide(settings: &GraphicsSettings, frames: usize, step: f32) -> Option<RgbaImage> {
    let mut renderer = headless()?;
    renderer.apply_graphics(settings);
    let built = SceneId::Grid.build(&mut renderer, [SIZE.0, SIZE.1]);
    built.apply_layers(&mut renderer);
    let fog = built.frame.fog.as_ref().map(|f| (f.start, f.end));
    for k in 0..frames {
        let x = step * k as f32;
        let camera = Camera::new(Vec3::new(x, -6.0, 4.5), Vec3::new(x, 14.0, 0.0));
        let mut frame = camera.frame(SIZE.0 as f32 / SIZE.1 as f32, built.frame.clear_color, fog);
        frame.camera_cut = k == 0;
        renderer.render(&frame, &built.instances).expect("render");
    }
    let image = renderer.read_output()?.ok();
    built.release(&mut renderer);
    image
}

#[test]
#[ignore = "needs a Radeon with FSR 4 and AMD's DLLs"]
fn fsr4_leads_the_chain_while_it_is_chosen() {
    let _gpu = test_support::serial();
    let Some(mut renderer) = headless() else { return };
    let resolved = renderer.apply_graphics(&settings(Upscaler::Fsr4, UpscaleQuality::Quality));
    assert!(resolved.is_exact(), "{:?}", resolved.downgrades);
    assert_eq!(renderer.post_passes(), ["fsr4"]);
    renderer.apply_graphics(&settings(Upscaler::Off, UpscaleQuality::Native));
    assert!(renderer.post_passes().is_empty());
}

/// wgpu clears an image it thinks nobody wrote; the picture of the DLL must not be one.
#[test]
#[ignore = "needs a Radeon with FSR 4 and AMD's DLLs"]
fn the_first_frame_is_not_black() {
    let _gpu = test_support::serial();
    let Some(native) = slide(&settings(Upscaler::Off, UpscaleQuality::Native), 1, 0.0) else { return };
    let first = slide(&settings(Upscaler::Fsr4, UpscaleQuality::Native), 1, 0.0).expect("FSR 4 was offered");
    let diff = compare(&native, &first, &Mask::all()).expect("same size");
    assert!(diff.mean < 12.0, "far from the plain picture: {diff}");
}

/// FSR 4 is nearer to the picture at the output size than bilinear scaling, on average and in the worst percent of the
/// pixels. The average is not when the colours are described to the DLL as linear.
#[test]
#[ignore = "needs a Radeon with FSR 4 and AMD's DLLs"]
fn a_moving_picture_keeps_its_edges() {
    let _gpu = test_support::serial();
    for step in [0.05, 0.3] {
        let picture = |upscaler, quality| slide(&settings(upscaler, quality), 40, step);
        let Some(native) = picture(Upscaler::Off, UpscaleQuality::Native) else { return };
        let worst = |upscaler: Upscaler| {
            let image = picture(upscaler, UpscaleQuality::Quality).expect("both are offered");
            let diff = compare(&native, &image, &Mask::all()).expect("same size");
            eprintln!("{}, {step} m a frame: {diff}", upscaler.name());
            (diff.mean, diff.p99)
        };
        let (fsr4, bilinear) = (worst(Upscaler::Fsr4), worst(Upscaler::Bilinear));
        assert!(fsr4.0 < bilinear.0 && fsr4.1 < bilinear.1, "{step} m a frame: FSR 4 {fsr4:?}, bilinear {bilinear:?}");
    }
}

/// A sky brighter than white, made darker again after the upscaler: a DLL that cuts it off at white shows a darker one.
#[test]
#[ignore = "needs a Radeon with FSR 4 and AMD's DLLs"]
fn colours_brighter_than_white_survive() {
    let _gpu = test_support::serial();
    let sky = |upscaler, brightness: f32| {
        let mut renderer = headless()?;
        let mut look = settings(upscaler, UpscaleQuality::Native);
        look.post.picture.look = blackbox_gfx::PictureLook::Natural;
        look.post.picture.strength = 1.0;
        renderer.apply_graphics(&look);
        let built = SceneId::Grid.build(&mut renderer, [SIZE.0, SIZE.1]);
        let camera = Camera::new(Vec3::new(0.0, -6.0, 4.5), Vec3::new(0.0, 14.0, 0.0));
        let frame = camera.frame(SIZE.0 as f32 / SIZE.1 as f32, [brightness; 3], None);
        for _ in 0..8 {
            renderer.render(&frame, &built.instances).expect("render");
        }
        let image = renderer.read_output()?.ok()?;
        built.release(&mut renderer);
        Some(i32::from(image.rgba[(20 * SIZE.0 as usize + 320) * 4]))
    };
    let Some(white) = sky(Upscaler::Off, 1.0) else { return };
    let native = sky(Upscaler::Off, 3.0).expect("a picture");
    let fsr4 = sky(Upscaler::Fsr4, 3.0).expect("FSR 4 was offered");
    eprintln!("white {white}, three times white: plain {native}, FSR 4 {fsr4}");
    assert!(native > white + 20, "the picture has to tell the two apart: {white} and {native}");
    assert!((fsr4 - native).abs() <= 3, "plain {native}, FSR 4 {fsr4}");
}

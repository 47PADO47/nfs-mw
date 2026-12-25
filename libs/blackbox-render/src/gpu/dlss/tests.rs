//! Strict SDK/GPU smoke test: missing runtime/hardware is a failure, never a skipped pass.
use blackbox_gfx::{AoMethod, AoQuality, AoSettings, GraphicsSettings, RenderBackend, UpscaleQuality, Upscaler};
use blackbox_gfx_testkit::SceneId;

#[test]
#[ignore = "requires signed Streamline 2.14.16 runtime and an RTX Vulkan or DX12 adapter"]
fn dlss_sdk_evaluates_quality_modes_and_dlaa_on_gpu() {
    let _ =
        env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).is_test(true).try_init();
    let _serial = super::super::test_support::serial();
    let (window, mut renderer) = super::test_window::TestWindow::renderer();
    assert!(renderer.capabilities().upscalers.contains(Upscaler::Dlss), "DLSS runtime must load on this RTX adapter");
    let built = SceneId::Grid.build(&mut renderer, [640, 360]);
    built.apply_layers(&mut renderer);
    for quality in [
        UpscaleQuality::Quality,
        UpscaleQuality::Balanced,
        UpscaleQuality::Performance,
        UpscaleQuality::UltraPerformance,
        UpscaleQuality::Native,
    ] {
        let settings = GraphicsSettings {
            upscaler: Upscaler::Dlss,
            upscale_quality: quality,
            ao: AoSettings { method: AoMethod::TemporalXeGtao, quality: AoQuality::Medium, ..Default::default() },
            ..Default::default()
        };
        renderer.surfaces = None;
        // SAFETY: the serial GPU lock excludes all other tests using this session.
        let idle = unsafe { super::native::bb_sl_evaluations() };
        assert!(renderer.apply_graphics(&settings).is_exact());
        assert_eq!(renderer.post_passes()[0], "dlss");
        assert!(renderer.surfaces.is_some(), "new settings draw a prewarm frame with DLSS too");
        assert_eq!(unsafe { super::native::bb_sl_evaluations() }, idle, "a prewarm frame must not evaluate DLSS");
        let expected = super::render_size(quality, (640, 360), 0).expect("SDK optimal size");
        assert_eq!(renderer.render_size(), expected);
        if quality == UpscaleQuality::Native {
            assert_eq!(expected, (640, 360));
        }
        // SAFETY: the serial GPU lock excludes all other tests using this session.
        let before = unsafe { super::native::bb_sl_evaluations() };
        for _ in 0..8 {
            assert!(renderer.render(&built.frame, &built.instances).expect("render"));
        }
        renderer.device.poll(wgpu::PollType::wait_indefinitely()).expect("GPU completion");
        assert_eq!(unsafe { super::native::bb_sl_evaluations() }, before + 8, "every frame must evaluate real DLSS");
    }
    renderer.apply_graphics(&GraphicsSettings { upscaler: Upscaler::Fsr3, ..Default::default() });
    assert_eq!(renderer.post_passes()[0], "fsr3");
    renderer.render(&built.frame, &built.instances).expect("FSR 3 after DLSS");
    renderer.apply_graphics(&GraphicsSettings {
        upscaler: Upscaler::Dlss,
        upscale_quality: UpscaleQuality::Native,
        ..Default::default()
    });
    window.resize((800, 450));
    renderer.resize(800, 450);
    assert_eq!(renderer.render_size(), (800, 450));
    renderer.render(&built.frame, &built.instances).expect("DLAA after resize");
    let before = unsafe { super::native::bb_sl_evaluations() };
    let rendered_before = renderer.frame_performance().rendered_frames;
    renderer.capture(320, 180, &built.frame, &built.instances).expect("independent screenshot");
    assert_eq!(renderer.frame_performance().rendered_frames, rendered_before, "captures do not count as game frames");
    assert_eq!(unsafe { super::native::bb_sl_evaluations() }, before, "captures must not evaluate DLSS");
    renderer.render(&built.frame, &built.instances).expect("DLAA after capture");
    assert_eq!(unsafe { super::native::bb_sl_evaluations() }, before + 1);
    exercise_reconstruction(&mut renderer, &built.frame, &built.instances);
    super::presentation_tests::exercise(&window, &mut renderer, &built);
    // Simulate a runtime loss: the next frame must resolve a truthful supported fallback.
    renderer.dlss.as_ref().unwrap().failed.store(true, std::sync::atomic::Ordering::Release);
    renderer.render(&built.frame, &built.instances).expect("fallback after runtime failure");
    assert_eq!(renderer.upscaler(), Upscaler::Fsr3);
    assert!(!renderer.capabilities().upscalers.contains(Upscaler::Dlss));
    built.release(&mut renderer);
    drop(renderer);
    drop(window);
    // Streamline plugin state cannot safely be initialized twice; a recreated renderer must fall back.
    let (_window, renderer) = super::test_window::TestWindow::renderer();
    assert!(!renderer.capabilities().upscalers.contains(Upscaler::Dlss));
}

/// Ray Reconstruction needs ray-traced shadows, so only a Vulkan run with `BLACKBOX_RT_REFLECTIONS=1` reaches it.
fn exercise_reconstruction(
    renderer: &mut crate::Renderer,
    frame: &blackbox_gfx::FrameParams,
    instances: &[blackbox_gfx::Instance],
) {
    if renderer.ray_reflections.is_none() {
        return;
    }
    assert!(renderer.reconstruction_supported(), "the Ray Reconstruction runtime must load on this RTX adapter");
    let (before, graphics) = (renderer.experiments, renderer.graphics);
    let lit = blackbox_gfx::FrameParams { light_dir: glam::Vec3::new(0.3, 0.2, -0.9).normalize(), ..*frame };
    // SAFETY: the serial GPU lock excludes all other tests using this session.
    let counts = || unsafe { (super::native::bb_sl_evaluations(), super::native::bb_sl_reconstructions()) };
    let (plain, reconstructed) = counts();
    renderer.set_render_experiments(blackbox_gfx::RenderExperiments {
        sun_shadows: true,
        ray_sun_shadows: true,
        ..before
    });
    for (enabled, preset) in [(true, 0), (true, 4), (true, 5), (true, 6), (false, 6)] {
        let ray_reconstruction = blackbox_gfx::RayReconstruction { enabled, preset, ..Default::default() };
        renderer.apply_graphics(&GraphicsSettings { ray_reconstruction, ..graphics });
        for _ in 0..4 {
            renderer.render(&lit, instances).expect("render");
        }
    }
    assert_eq!(counts(), (plain + 4, reconstructed + 16), "each setting must run its own network");
    renderer.apply_graphics(&graphics);
    renderer.set_render_experiments(before);
}

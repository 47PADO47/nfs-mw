//! Fixed luminance scenes isolate the meter from artwork, grading and tone mapping.
use super::*;
use blackbox_gfx::settings::post::AutoExposure;

#[test]
fn histogram_shader_validates() {
    validate("auto-exposure", include_str!("../../shaders/auto_exposure.wgsl"));
    validate("exposure apply", &super::super::filter::filter_source(include_str!("../../shaders/exposure_apply.wgsl")));
}

#[test]
#[ignore = "needs a Vulkan GPU"]
fn auto_exposure_preserves_daylight_rejects_outliers_and_resets_on_cut() {
    let _gpu = crate::gpu::test_support::serial();
    let gpu = Gpu::new(wgpu::Backends::VULKAN);
    let tuning = AutoExposure {
        neutral_log_luminance: [-4.0, -1.0],
        min_ev: -0.5,
        max_ev: 1.0,
        compensation_ev: 0.0,
        brighten_rate: 0.0,
        darken_rate: 0.0,
    };
    let mut chain = gpu.chain_with(PostSettings { auto_exposure: Some(tuning), ..Default::default() });
    let day = "return vec4<f32>(0.25, 0.25, 0.25, 1.0);";
    let tunnel = "let c = select(0.03125, 20.0, pos.x < 6.0); return vec4<f32>(vec3<f32>(c), 1.0);";
    let red = |pixels: Vec<[u8; 4]>| pixels[32][0];
    assert_eq!(red(gpu.run(&mut chain, (64, 64), day)), 64);
    assert_eq!(red(gpu.run(&mut chain, (64, 64), tunnel)), 8, "zero rate retains daylight EV");
    chain.camera_cut();
    assert_eq!(red(gpu.run(&mut chain, (64, 64), tunnel)), 15, "trim bright exit and snap to the dark interior");
    chain.camera_cut();
    assert_eq!(red(gpu.run(&mut chain, (64, 64), day)), 64);
}

#[test]
#[ignore = "needs a Vulkan GPU"]
fn settings_rebuilds_and_prewarm_frames_keep_the_adapted_exposure() {
    let _gpu = crate::gpu::test_support::serial();
    let gpu = Gpu::new(wgpu::Backends::VULKAN);
    // Zero rates: only a fresh pass or a camera cut moves the exposure, so any reset shows as a snap.
    let tuning = AutoExposure {
        neutral_log_luminance: [-4.0, -1.0],
        min_ev: -0.5,
        max_ev: 1.0,
        compensation_ev: 0.0,
        brighten_rate: 0.0,
        darken_rate: 0.0,
    };
    let mut chain = gpu.chain_with(PostSettings { auto_exposure: Some(tuning), ..Default::default() });
    let day = "return vec4<f32>(0.25, 0.25, 0.25, 1.0);";
    let tunnel = "let c = select(0.03125, 20.0, pos.x < 6.0); return vec4<f32>(vec3<f32>(c), 1.0);";
    let black = "return vec4<f32>(0.0, 0.0, 0.0, 1.0);";
    let red = |pixels: Vec<[u8; 4]>| pixels[32][0];
    assert_eq!(red(gpu.run(&mut chain, (64, 64), day)), 64);
    // Any post-setting change rebuilds the chain; a fresh pass would snap to the tunnel (15).
    let changed = AutoExposure { compensation_ev: 0.25, ..tuning };
    chain.set_effects(&gpu.device, PostSettings { auto_exposure: Some(changed), ..Default::default() });
    assert_eq!(red(gpu.run(&mut chain, (64, 64), tunnel)), 8, "the rebuild keeps the daylight exposure");
    // A prewarm frame is an empty black scene with a camera cut; it must neither meter nor snap.
    chain.set_warming(true);
    chain.camera_cut();
    let _ = gpu.run(&mut chain, (64, 64), black);
    chain.set_warming(false);
    assert_eq!(red(gpu.run(&mut chain, (64, 64), tunnel)), 8, "the warm frame leaves the exposure alone");
}

#[test]
#[ignore = "needs a Vulkan GPU"]
fn highlight_rolloff_preserves_colour_and_lightning_does_not_change_history() {
    let _gpu = crate::gpu::test_support::serial();
    let gpu = Gpu::new(wgpu::Backends::VULKAN);
    let tuning = AutoExposure {
        neutral_log_luminance: [-2.0, -1.0],
        min_ev: -0.5,
        max_ev: 0.45,
        compensation_ev: 0.0,
        brighten_rate: 0.0,
        darken_rate: 100_000.0,
    };
    let mut chain = gpu.chain_with(PostSettings { auto_exposure: Some(tuning), ..Default::default() });
    let road = "let c = select(vec3(0.0625), vec3(0.9, 0.6, 0.3), pos.x < 4.0); return vec4(c, 1.0);";
    let lit = "return vec4(0.5, 0.5, 0.5, 1.0);";
    let before = gpu.run(&mut chain, (64, 64), road);
    assert_eq!(before[32][0], 22, "dark pavement keeps the lift");
    assert!(near(before[0], [230, 153, 77, 255], 1), "no clipping or hue shift");
    let strike = gpu.run_with_lightning(&mut chain, (64, 64), lit, 1.0);
    assert!(strike[0][0].abs_diff(128) <= 1, "the transient gets no extra gain");
    assert_eq!(gpu.run(&mut chain, (64, 64), road), before, "no dark tail after the flash");
    chain.camera_cut();
    let cut = gpu.run_with_lightning(&mut chain, (64, 64), road, 0.01);
    assert_eq!(cut[32][0], 16, "no stale exposure from the previous camera");
    assert_eq!(gpu.run(&mut chain, (64, 64), road), before, "first clear frame still snaps");
    assert!(gpu.run(&mut chain, (64, 64), lit)[0][0] < 125, "sustained light still darkens");
}

#[test]
#[ignore = "needs a Vulkan GPU"]
fn a_photo_pulse_uses_the_larger_gain_without_multiplying_the_two() {
    use crate::gpu::post::treatment;
    use blackbox_gfx::{ColourLook, ColourTreatment};
    let _gpu = crate::gpu::test_support::serial();
    let gpu = Gpu::new(wgpu::Backends::VULKAN);
    let tuning = AutoExposure {
        neutral_log_luminance: [-2.0, -1.0],
        min_ev: -0.5,
        max_ev: 0.45,
        compensation_ev: 0.0,
        brighten_rate: 0.0,
        darken_rate: 0.0,
    };
    let settings = PostSettings { auto_exposure: Some(tuning), colour_treatment: 1.0, ..Default::default() };
    let mut chain = gpu.chain_with(settings);
    let identity = ColourTreatment {
        tint: [0.0; 3],
        luminance: [1.0 / 3.0; 3],
        desaturation: 1.0,
        black_intensity: 0.0,
        colour_intensity: 0.0,
        black_curve: [1.0; 4],
        colour_curve: [0.0; 4],
    };
    chain.set_treatment(
        &gpu.device,
        Some(treatment::Profile {
            settings: identity,
            gain: treatment::gain_texture(&gpu.device, &gpu.queue, None),
            luma_format: HDR_FORMAT,
        }),
    );
    let red = |chain: &mut PostChain| gpu.run(chain, (16, 16), "return vec4(0.0625, 0.0625, 0.0625, 1.0);")[0][0];
    assert_eq!(red(&mut chain), 22);
    chain.set_look(ColourLook { brightness: 2.0, ..Default::default() });
    assert_eq!(red(&mut chain), 32);
    chain.set_effects(&gpu.device, PostSettings { colour_treatment: 0.0, ..settings });
    assert_eq!(red(&mut chain), 22, "a disabled treatment supplies no flash");
    chain.set_look(ColourLook::default());
    chain.set_effects(&gpu.device, settings);
    assert_eq!(red(&mut chain), 22);
    chain.set_effects(&gpu.device, PostSettings { auto_exposure: None, ..settings });
    assert_eq!(red(&mut chain), 16, "off keeps the original scene");
}

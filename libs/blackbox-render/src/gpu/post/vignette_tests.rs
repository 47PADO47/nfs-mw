//! GPU checks for the separate user vignette and frame-generation suppression.
use super::PostChain;
use super::tests::Gpu;
use blackbox_gfx::PostSettings;

#[test]
#[ignore = "requires a Vulkan GPU"]
fn vignette_is_suppressed_only_while_frame_generation_is_active() {
    let _guard = crate::gpu::test_support::serial();
    let gpu = Gpu::new(wgpu::Backends::VULKAN);
    let mut chain = PostChain::new(&gpu.device, None);
    chain.set_effects(&gpu.device, PostSettings { vignette: 0.65, ..Default::default() });
    let size = (64, 64);
    let color = wgpu::Color { r: 0.8, g: 0.8, b: 0.8, a: 1.0 };
    let off = gpu.run_with_fg(&mut chain, size, color, size, None, false);
    let on = gpu.run_with_fg(&mut chain, size, color, size, None, true);
    assert!(off[0][0] + 50 < on[0][0], "corner should darken when frame generation is off");
    assert_eq!(off[32 * 64 + 32], on[32 * 64 + 32], "centre is unchanged");
    let resumed = gpu.run_with_fg(&mut chain, size, color, size, None, false);
    assert_eq!(off, resumed, "vignette returns when frame generation stops");
}

#[test]
#[ignore = "requires a Vulkan GPU"]
fn treatment_gain_is_neutral_with_and_without_frame_generation() {
    let _guard = crate::gpu::test_support::serial();
    let gpu = Gpu::new(wgpu::Backends::VULKAN);
    let mut chain = PostChain::new(&gpu.device, None);
    let profile = blackbox_gfx::ColourTreatment {
        tint: [1.0; 3],
        luminance: [1.0 / 3.0; 3],
        desaturation: 1.0,
        black_intensity: 0.0,
        colour_intensity: 0.0,
        black_curve: [0.0; 4],
        colour_curve: [0.0; 4],
    };
    let gain = blackbox_gfx::RgbaImage::new(1, 1, vec![0, 0, 128, 255]).unwrap();
    chain.set_treatment(
        &gpu.device,
        Some(super::treatment::Profile {
            settings: profile,
            gain: super::treatment::gain_texture(&gpu.device, &gpu.queue, Some(&gain)),
            luma_format: crate::gpu::targets::HDR_FORMAT,
        }),
    );
    chain.set_effects(&gpu.device, PostSettings { colour_treatment: 1.0, ..Default::default() });
    let size = (16, 16);
    let color = wgpu::Color { r: 0.4, g: 0.4, b: 0.4, a: 1.0 };
    let normal = gpu.run_with_fg(&mut chain, size, color, size, None, false);
    let fg = gpu.run_with_fg(&mut chain, size, color, size, None, true);
    assert_eq!(normal, fg, "the legacy gain is neutral regardless of frame generation");
    assert!((normal[0][0] as i32 - 102).abs() <= 1, "the treatment uses unit gain");
    assert_eq!(normal, gpu.run_with_fg(&mut chain, size, color, size, None, false));
}

#[test]
#[ignore = "requires a Vulkan GPU"]
fn treatment_vignette_and_idle_mask_match_three_draws() {
    use blackbox_gfx::{FocusFilter, RgbaImage};

    let _guard = crate::gpu::test_support::serial();
    let gpu = Gpu::new(wgpu::Backends::VULKAN);
    let mut chain = PostChain::new(&gpu.device, None);
    let mask = RgbaImage::new(1, 1, vec![0, 100, 200, 255]).unwrap();
    chain.set_treatment(
        &gpu.device,
        Some(super::treatment::Profile {
            settings: blackbox_gfx::ColourTreatment {
                tint: [0.8, 0.6, 0.4],
                luminance: [1.0 / 3.0; 3],
                desaturation: 0.35,
                black_intensity: 0.4,
                colour_intensity: 0.7,
                black_curve: [0.4; 4],
                colour_curve: [0.2; 4],
            },
            gain: super::treatment::gain_texture(&gpu.device, &gpu.queue, None),
            luma_format: crate::gpu::targets::HDR_FORMAT,
        }),
    );
    chain.set_effects(&gpu.device, PostSettings { colour_treatment: 0.34, vignette: 0.26, ..Default::default() });
    chain.set_focus_mask(&gpu.device, &gpu.queue, Some(&mask));
    let size = (127, 65);
    let colour = wgpu::Color { r: 1.24, g: 0.42, b: 0.06, a: 1.0 };
    let mut samples = Vec::new();
    for (weight, generation) in [(0.0, false), (0.8, false), (0.0, true), (0.0, false)] {
        chain.set_focus_filter(&gpu.device, FocusFilter { vignette: weight, ..Default::default() });
        chain.fuse = false;
        let reference = gpu.run_with_fg(&mut chain, size, colour, size, None, generation);
        chain.fuse = true;
        let actual = gpu.run_with_fg(&mut chain, size, colour, size, None, generation);
        assert!(reference.iter().zip(&actual).all(|(p, q)| p.iter().zip(q).all(|(a, b)| a.abs_diff(*b) <= 1)));
        samples.push(actual[0]);
    }
    assert!(samples[1][1] > samples[0][1], "the active mask must still brighten the image");
    assert!(samples[2][1] > samples[0][1], "frame generation suppresses the vignette");
    assert_eq!(samples[0], samples[3]);
}

//! Independent flat-field and spatial probes of the installed-look compositor.

use super::*;
use crate::gpu::post::{treatment, treatment_composite};
use blackbox_gfx::{ColourLook, ColourTreatment, RgbaImage};

#[test]
fn treatment_shaders_and_uniform_layout_validate() {
    validate("treatment filter", &treatment::filter_wgsl());
    let module = validate_composite();
    let uniform = module.global_variables.iter().find(|(_, g)| g.space == wgpu::naga::AddressSpace::Uniform).unwrap().1;
    assert_eq!(
        module.types[uniform.ty].inner.size(module.to_ctx()) as usize,
        std::mem::size_of::<treatment_composite::Parameters>()
    );
}

fn profile() -> ColourTreatment {
    ColourTreatment {
        tint: [1.0, 0.5, 0.25],
        luminance: [1.0 / 3.0; 3],
        desaturation: 0.25,
        black_intensity: 0.5,
        colour_intensity: 1.0,
        black_curve: [0.4; 4],
        colour_curve: [0.2; 4],
    }
}

fn settings(grade: bool) -> PostSettings {
    PostSettings { colour_treatment: f32::from(grade), ..Default::default() }
}

#[test]
#[ignore = "needs a Vulkan GPU"]
fn scene_treatment_vulkan() {
    check(wgpu::Backends::VULKAN);
}

#[cfg(target_os = "windows")]
#[test]
#[ignore = "needs a Direct3D 12 GPU"]
fn scene_treatment_dx12() {
    check(wgpu::Backends::DX12);
}

fn check(backend: wgpu::Backends) {
    let _guard = crate::gpu::test_support::serial();
    let gpu = Gpu::new(backend);
    let mut chain = PostChain::new(&gpu.device, None);
    chain.set_treatment(
        &gpu.device,
        Some(treatment::Profile {
            settings: profile(),
            gain: treatment::gain_texture(&gpu.device, &gpu.queue, None),
            luma_format: HDR_FORMAT,
        }),
    );
    let flat = "return vec4<f32>(0.6, 0.4, 0.2, 1.0);";
    for (grade, expected) in [(false, [0.6, 0.4, 0.2]), (true, [0.435, 0.32, 0.255])] {
        chain.set_effects(&gpu.device, settings(grade));
        for size in [(64, 64), (13, 7), (1, 1)] {
            let image = gpu.run(&mut chain, size, flat);
            let wanted = [byte(expected[0]), byte(expected[1]), byte(expected[2]), 255];
            assert!(
                image.iter().all(|&p| near(p, wanted, 2)),
                "{backend:?} grade={grade} {size:?}: {:?} vs {wanted:?}",
                image[0]
            );
            assert_eq!(image, gpu.run(&mut chain, size, flat), "no frame history or animated noise");
        }
    }
    let replacement = blackbox_gfx::ColourTreatmentOverride {
        tint: [0.68, 0.62, 0.03],
        desaturation: 0.8,
        colour_intensity: 0.75,
        black_intensity: 0.4,
    };
    chain.set_effects(&gpu.device, PostSettings { colour_treatment_override: Some(replacement), ..settings(true) });
    let image = gpu.run(&mut chain, (16, 16), flat);
    // Independent flat-profile equation: base=(.56,.4,.24), black=.76, colour=.15.
    let expected = [byte(0.4868), byte(0.3412), byte(0.1833), 255];
    assert!(image.iter().all(|&p| near(p, expected, 2)), "parameter replacements: {:?} vs {expected:?}", image[0]);
    chain.set_effects(&gpu.device, settings(true));
    assert!(
        gpu.run(&mut chain, (16, 16), flat).iter().all(|&p| near(p, [111, 82, 65, 255], 2)),
        "clearing replacements restores the unchanged authored profile"
    );
    // A missing profile bypasses grading; authored screen gain is neutralized independently of the profile.
    chain.set_treatment(&gpu.device, None);
    chain.set_effects(&gpu.device, settings(true));
    assert!(chain.names().is_empty(), "missing profile adds no colour pass");
    assert!(gpu.run(&mut chain, (16, 16), flat).iter().all(|&p| near(p, [153, 102, 51, 255], 1)));
    chain.set_effects(&gpu.device, PostSettings::default());
    let gain = RgbaImage::new(1, 2, vec![0, 0, 64, 255, 0, 0, 192, 255]).unwrap();
    let identity = ColourTreatment { desaturation: 1.0, black_intensity: 0.0, colour_intensity: 0.0, ..profile() };
    chain.set_treatment(
        &gpu.device,
        Some(treatment::Profile {
            settings: identity,
            gain: treatment::gain_texture(&gpu.device, &gpu.queue, Some(&gain)),
            luma_format: HDR_FORMAT,
        }),
    );
    chain.set_effects(&gpu.device, settings(true));
    let image = gpu.run(&mut chain, (16, 16), "return vec4<f32>(0.4,0.4,0.4,1.0);");
    assert!(image.iter().all(|&pixel| near(pixel, [102, 102, 102, 255], 1)), "screen gain is neutral");
    chain.set_treatment(
        &gpu.device,
        Some(treatment::Profile {
            settings: profile(),
            gain: treatment::gain_texture(&gpu.device, &gpu.queue, None),
            luma_format: OUTPUT_FORMAT,
        }),
    );
    assert!(
        gpu.run(&mut chain, (13, 7), flat).iter().all(|&p| near(p, [111, 82, 65, 255], 2)),
        "grading also runs with non-HDR luminance targets"
    );
    check_original_coefficients(&gpu, &mut chain);
    check_look(&gpu, &mut chain);
    check_roll_off(&gpu, &mut chain);
}

/// What the treatment made of a flat colour before there was a roll-off, cut off at white.
fn cut_off(p: &ColourTreatment, strength: f32, colour: [f32; 3]) -> [u8; 4] {
    let luma: f32 = colour.iter().zip(p.luminance).map(|(c, w)| c * w).sum();
    let curve = |c: [f32; 4]| {
        let u = 1.0 - luma;
        c[0] * u * u * u + 3.0 * c[1] * u * u * luma + 3.0 * c[2] * u * luma * luma + c[3] * luma * luma * luma
    };
    let black = 1.0 + (curve(p.black_curve) - 1.0) * p.black_intensity;
    let added = curve(p.colour_curve) * p.colour_intensity;
    let shown = |i: usize| {
        let base = luma + (colour[i] - luma) * p.desaturation;
        let graded = base * black + colour[i] * p.tint[i] * added;
        byte((colour[i] + (graded - colour[i]) * strength).clamp(0.0, 1.0))
    };
    [shown(0), shown(1), shown(2), 255]
}

/// Without the roll-off the picture is the hard-cut one, at every strength. With it nothing but a source of light is cut at
/// white, brighter stays brighter, a hue holds better, and the deepest shadows keep more light.
fn check_roll_off(gpu: &Gpu, chain: &mut PostChain) {
    let bright = ColourTreatment {
        black_curve: [0.05, 0.2, 1.1, 1.0],
        black_intensity: 0.9,
        colour_curve: [0.8; 4],
        ..profile()
    };
    chain.set_treatment(
        &gpu.device,
        Some(treatment::Profile {
            settings: bright,
            gain: treatment::gain_texture(&gpu.device, &gpu.queue, None),
            luma_format: HDR_FORMAT,
        }),
    );
    let mut at = |roll_off: bool, strength: f32, colour: [f32; 3]| {
        let wanted = PostSettings { treatment_roll_off: roll_off, colour_treatment: strength, ..settings(true) };
        chain.set_effects(&gpu.device, wanted);
        let [r, g, b] = colour;
        gpu.run(chain, (16, 16), &format!("return vec4<f32>({r:?}, {g:?}, {b:?}, 1.0);"))[0]
    };
    for strength in [0.25, 0.5, 0.8, 1.0] {
        for colour in [[0.02; 3], [0.1; 3], [0.4, 0.3, 0.2], [0.7, 0.75, 0.8], [0.9, 0.45, 0.2], [0.95; 3], [1.0; 3]] {
            let (drawn, before) = (at(false, strength, colour), cut_off(&bright, strength, colour));
            assert!(near(drawn, before, 1), "off is the old picture: {strength} {colour:?}: {drawn:?} vs {before:?}");
        }
    }
    let lamp = [0.25, 0.5, 0.75, 1.0].map(|strength| at(true, strength, [1.2, 1.15, 1.05]));
    assert!(lamp.iter().all(|p| p[..3].iter().all(|&c| c >= 250)), "a lamp stays white: {lamp:?}");
    let sidewalk: Vec<_> = (0..=20u8).map(|i| at(true, f32::from(i) / 20.0, [0.7, 0.7, 0.58])).collect();
    let steps: Vec<_> = sidewalk.windows(2).map(|w| w[1][0].abs_diff(w[0][0])).collect();
    assert!(steps.iter().all(|&step| step <= 8), "no jump along the strength: {sidewalk:?}");
    let mut shown = |roll_off: bool, colour: [f32; 3]| at(roll_off, 1.0, colour);
    assert_eq!(shown(false, [0.8; 3])[0], 255, "the plain treatment cuts off");
    let greys = [0.02, 0.2, 0.4, 0.55, 0.65, 0.73].map(|v| shown(true, [v; 3]));
    assert!(greys.windows(2).all(|w| (0..3).all(|c| w[0][c] < w[1][c])), "brighter stays brighter: {greys:?}");
    assert!(greys[5][0] < 255, "a bright surface is not white: {greys:?}");
    assert!(shown(true, [1.0; 3])[0] >= 254, "white is still white");
    assert!(shown(true, [0.1; 3])[1] > shown(false, [0.1; 3])[1], "shadows keep more light");
    let red = [0.9, 0.45, 0.2];
    let ratio = |p: [u8; 4]| f32::from(p[1]) / f32::from(p[0]);
    let (soft, hard) = (shown(true, red), shown(false, red));
    assert!(soft[0] < 255 && hard[0] == 255, "{soft:?} {hard:?}");
    assert!(ratio(soft) < ratio(hard), "red stays red: {soft:?} {hard:?}");
}

/// A look set per frame replaces the profile's values in place, its brightness multiplies the graded colour, a pass
/// rebuild keeps both, and a new profile resets them.
fn check_look(gpu: &Gpu, chain: &mut PostChain) {
    let installed = |settings| treatment::Profile {
        settings,
        gain: treatment::gain_texture(&gpu.device, &gpu.queue, None),
        luma_format: HDR_FORMAT,
    };
    chain.set_treatment(&gpu.device, Some(installed(profile())));
    chain.set_effects(&gpu.device, settings(true));
    let flat = "return vec4<f32>(0.6, 0.4, 0.2, 1.0);";
    let names = chain.names();
    let identity = ColourTreatment { desaturation: 1.0, black_intensity: 0.0, colour_intensity: 0.0, ..profile() };
    let look = |weight, brightness| ColourLook { target: Some(identity), weight, brightness };
    assert!(chain.set_look(look(1.0, 1.0)));
    assert!(!chain.set_look(look(1.0, 1.0)), "the same look again changes nothing");
    assert_eq!(chain.names(), names, "a look builds no pass");
    let shown = |chain: &mut PostChain, wanted: [f32; 3], what: &str| {
        let image = gpu.run(chain, (16, 16), flat);
        let wanted = [byte(wanted[0]), byte(wanted[1]), byte(wanted[2]), 255];
        assert!(image.iter().all(|&p| near(p, wanted, 2)), "{what}: {:?} vs {wanted:?}", image[0]);
    };
    shown(chain, [0.6, 0.4, 0.2], "the identity look at full weight");
    assert!(chain.set_look(look(1.0, 1.5)));
    shown(chain, [0.9, 0.6, 0.3], "brightness 1.5");
    chain.set_effects(&gpu.device, PostSettings { colour_treatment: 0.5, ..Default::default() });
    shown(chain, [0.9, 0.6, 0.3], "a rebuilt pass keeps the look and the brightness");
    assert!(chain.set_look(look(0.0, 1.0)));
    let image = gpu.run(chain, (16, 16), flat);
    assert!(image.iter().all(|&p| near(p, [132, 92, 58, 255], 2)), "no weight: the loaded profile: {:?}", image[0]);
    // The parameter replacements change the profile the look blends from, not the target.
    let replacement = blackbox_gfx::ColourTreatmentOverride {
        tint: [0.68, 0.62, 0.03],
        desaturation: 0.8,
        colour_intensity: 0.75,
        black_intensity: 0.4,
    };
    chain.set_effects(&gpu.device, PostSettings { colour_treatment_override: Some(replacement), ..settings(true) });
    let image = gpu.run(chain, (16, 16), flat);
    assert!(image.iter().all(|&p| near(p, [124, 87, 47, 255], 2)), "the replaced profile: {:?}", image[0]);
    assert!(chain.set_look(look(1.0, 1.0)));
    shown(chain, [0.6, 0.4, 0.2], "the target as it is, whatever the replacements");
    let unknown = ColourLook { brightness: f32::NAN, ..look(1.0, 1.0) };
    assert!(!chain.set_look(unknown), "a brightness that is not a number is taken as 1");
    chain.set_treatment(&gpu.device, Some(installed(profile())));
    chain.set_effects(&gpu.device, settings(true));
    let image = gpu.run(chain, (16, 16), flat);
    assert!(image.iter().all(|&p| near(p, [111, 82, 65, 255], 2)), "a new profile resets the look: {:?}", image[0]);
}

/// Measured original PC program outputs, using only synthetic flat textures.
/// Both black-only and combined original programs agree on the neutral rows.
fn check_original_coefficients(gpu: &Gpu, chain: &mut PostChain) {
    chain.set_treatment(
        &gpu.device,
        Some(treatment::Profile {
            settings: profile(),
            gain: treatment::gain_texture(&gpu.device, &gpu.queue, None),
            luma_format: HDR_FORMAT,
        }),
    );
    let cases = [
        (0.0, [102, 102, 102, 255], [93, 87, 78, 255]),
        (0.2, [112, 102, 92, 255], [101, 87, 70, 255]),
        (0.8, [143, 102, 61, 255], [124, 87, 47, 255]),
        (1.0, [153, 102, 51, 255], [132, 87, 39, 255]),
    ];
    for (coefficient, neutral, supplied_mod) in cases {
        for (mod_parameters, expected) in [(false, neutral), (true, supplied_mod)] {
            chain.set_effects(
                &gpu.device,
                PostSettings {
                    colour_treatment_override: Some(blackbox_gfx::ColourTreatmentOverride {
                        tint: [0.68, 0.62, 0.03],
                        desaturation: coefficient,
                        colour_intensity: if mod_parameters { 0.75 } else { 0.0 },
                        black_intensity: if mod_parameters { 0.4 } else { 0.0 },
                    }),
                    ..settings(true)
                },
            );
            let image = gpu.run(chain, (16, 16), "return vec4<f32>(0.6,0.4,0.2,1.0);");
            assert!(
                image.iter().all(|&p| near(p, expected, 2)),
                "original coefficient={coefficient} mod_parameters={mod_parameters}: {:?} vs {expected:?}",
                image[0]
            );
        }
    }
}

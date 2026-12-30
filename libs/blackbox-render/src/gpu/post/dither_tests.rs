use super::super::PostChain;
use super::super::dither::{helps, output_wgsl, values};
use super::super::tests::Gpu;
use blackbox_gfx::PostSettings;

#[test]
fn only_eight_bit_outputs_need_noise() {
    assert!(helps(wgpu::TextureFormat::Bgra8Unorm) && !helps(wgpu::TextureFormat::Rgba16Float));
}

#[test]
fn the_noise_has_every_value_equally_often() {
    let mut counts = [0; 256];
    for value in values() {
        counts[usize::from(value)] += 1;
    }
    assert_eq!(counts, [16; 256]);
}

#[test]
fn the_output_shader_is_valid() {
    let module = naga::front::wgsl::parse_str(&output_wgsl()).unwrap();
    let mut validator = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), Default::default());
    validator.validate(&module).unwrap();
}

fn chain_with(gpu: &Gpu, dither: bool) -> PostChain {
    let mut chain = PostChain::new(&gpu.device, None);
    chain.set_effects(&gpu.device, PostSettings { dither, ..PostSettings::default() });
    chain
}

#[test]
#[ignore = "needs a Vulkan GPU"]
fn post_effects_dither_vulkan() {
    let gpu = Gpu::new(wgpu::Backends::VULKAN);
    let level = |level: f64| {
        let [r, g, b] = [level, level + 0.25, level + 0.5].map(|v| v / 255.0);
        wgpu::Color { r, g, b, a: 1.0 }
    };
    let mut chain = chain_with(&gpu, true);
    let mut plain = chain_with(&gpu, false);
    for (scene, out) in [((128, 128), (128, 128)), ((64, 64), (128, 128))] {
        // Levels that the 16-bit picture can hold.
        for base in [1.0, 13.1, 20.3, 127.5] {
            let picture = gpu.run(&mut chain, scene, level(base), out);
            assert_eq!(picture, gpu.run(&mut chain, scene, level(base), out), "the noise stands still");
            for (channel, wanted) in [base, base + 0.25, base + 0.5].into_iter().enumerate() {
                let values = || picture.iter().map(|pixel| f64::from(pixel[channel]));
                let mean = values().sum::<f64>() / picture.len() as f64;
                assert!((mean - wanted).abs() < 0.03, "{wanted} became {mean}");
                assert!(values().all(|v| (v - wanted).abs() <= 1.5), "noise of one step around {wanted}");
            }
            let flat = gpu.run(&mut plain, scene, level(base), out);
            assert!(flat.iter().all(|pixel| *pixel == flat[0]), "without the setting nothing changes");
        }
        for (colour, byte) in [(wgpu::Color::BLACK, 0), (wgpu::Color::WHITE, 255)] {
            let picture = gpu.run(&mut chain, scene, colour, out);
            assert!(picture.iter().all(|pixel| pixel[..3] == [byte; 3]), "{byte} stays as it is");
        }
    }
}

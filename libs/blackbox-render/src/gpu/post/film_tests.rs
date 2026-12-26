use std::time::Duration;

use super::{Gpu, near, validate};
use crate::gpu::post::{Extent, PassContext, PassIo, PostPass, film};
use blackbox_gfx::{Antialiasing, FilmEffects, LensBend, PostSettings};

const SIZE: (u32, u32) = (128, 72);
const GREY: &str = "return vec4<f32>(0.5,0.5,0.5,1.0);";

#[test]
fn the_film_shader_and_uniform_validate() {
    let module = validate("film", &film::source());
    assert_eq!(module.entry_points.len(), 2);
    let uniform = module.global_variables.iter().find(|(_, g)| g.space == wgpu::naga::AddressSpace::Uniform).unwrap().1;
    assert_eq!(module.types[uniform.ty].inner.size(module.to_ctx()), 32);
}

#[test]
fn the_grain_keeps_the_same_pace_at_any_frame_rate() {
    let pictures = |rate: u32| {
        let seeds: std::collections::HashSet<u32> =
            (0..rate).map(|frame| film::seed(Duration::from_secs_f64(f64::from(frame) / f64::from(rate)))).collect();
        seeds.len()
    };
    assert_eq!([30, 60, 144, 360].map(pictures), [24; 4]);
}

#[test]
fn the_grain_grows_with_the_picture_and_never_below_a_pixel() {
    let film = FilmEffects { grain: 1.0, ..Default::default() };
    let size = |lines| film::params(film, lines, 0, true).a[3];
    assert_eq!([size(720), size(1440), size(2160)], [1.0, 1.0, 1.5]);
    assert_eq!(film::params(film, 720, 0, true).a[0], 0.0, "grain alone bends nothing");
}

/// A pass that writes the output size, as the spatial upscalers do.
struct Upscale;

impl PostPass for Upscale {
    fn name(&self) -> &'static str {
        "upscale"
    }
    fn extent(&self) -> Extent {
        Extent::Output
    }
    fn encode(&mut self, _: &PassContext<'_>, _: &PassIo<'_>, _: &mut wgpu::CommandEncoder) {}
}

#[test]
#[ignore = "needs a Vulkan GPU"]
fn film_vulkan() {
    let _guard = crate::gpu::test_support::serial();
    let gpu = Gpu::new(wgpu::Backends::VULKAN);
    let with = |film| PostSettings { film, ..PostSettings::default() };
    let mean = |image: &[[u8; 4]]| image.iter().map(|p| f64::from(p[1])).sum::<f64>() / image.len() as f64;
    let spread = |image: &[[u8; 4]]| {
        let middle = mean(image);
        (image.iter().map(|p| (f64::from(p[1]) - middle).powi(2)).sum::<f64>() / image.len() as f64).sqrt()
    };

    // Off is not in the chain, and it stays behind an upscaler that comes later.
    let mut chain = gpu.chain_with(PostSettings::default());
    assert!(chain.names().is_empty());
    let grain = FilmEffects { grain: 1.0, ..Default::default() };
    chain.set_effects(&gpu.device, PostSettings { antialiasing: Antialiasing::Fxaa, ..with(grain) });
    chain.insert(usize::MAX, Box::new(Upscale));
    assert_eq!(chain.names(), ["fxaa", "upscale", film::NAME]);
    chain.set_effects(&gpu.device, PostSettings::default());
    assert_eq!(chain.names(), ["upscale"]);

    // Grain: around the same brightness, less of it in the dark, none in black.
    let mut chain = gpu.chain_with(with(grain));
    let grey = gpu.run(&mut chain, SIZE, GREY);
    assert!((mean(&grey) - 127.5).abs() < 2.0, "mean {}", mean(&grey));
    let sky = gpu.run(&mut chain, SIZE, "return vec4<f32>(0.7,0.7,0.7,1.0);");
    let road = gpu.run(&mut chain, SIZE, "return vec4<f32>(0.25,0.25,0.25,1.0);");
    assert!((15.0..40.0).contains(&spread(&road)), "road {}", spread(&road));
    assert!(spread(&sky) < spread(&road) * 0.55, "sky {}", spread(&sky));
    let dark = gpu.run(&mut chain, SIZE, "return vec4<f32>(0.08,0.08,0.08,1.0);");
    assert!(spread(&dark) > 0.5 && spread(&dark) < spread(&road) * 0.35, "dark {}", spread(&dark));
    let black = gpu.run(&mut chain, SIZE, "return vec4<f32>(0.0,0.0,0.0,1.0);");
    assert!(black.iter().all(|p| near(*p, [0, 0, 0, 255], 0)));

    // The bend: a flat picture stays flat to its last pixel (no border), and a line lands where a mark would.
    let mut chain = gpu.chain_with(with(FilmEffects { lens: 1.0, ..Default::default() }));
    let flat = gpu.run(&mut chain, SIZE, GREY);
    assert!(flat.iter().all(|p| near(*p, [128, 128, 128, 255], 1)));
    let line = "let on = abs(pos.x - 100.0) < 1.5; return vec4<f32>(vec3<f32>(select(0.0, 1.0, on)), 1.0);";
    let image = gpu.run(&mut chain, SIZE, line);
    let row = &image[36 * 128..37 * 128];
    let (sum, weight) = row.iter().enumerate().fold((0.0, 0.0), |(sum, weight), (x, p)| {
        let light = f64::from(p[1]);
        (sum + (x as f64 + 0.5) * light, weight + light)
    });
    let expected = 64.0 + LensBend::new(1.0).shown_at([36.0, 0.5], [64.0, 36.0])[0];
    assert!((sum / weight - f64::from(expected)).abs() < 0.4, "line at {} for {expected}", sum / weight);

    // The fringes: red outside, blue inside, green in place, and the middle untouched.
    let size = (1280, 72);
    let mut chain = gpu.chain_with(with(FilmEffects { fringe: 1.0, ..Default::default() }));
    let half = "return vec4<f32>(vec3<f32>(select(0.0, 1.0, pos.x > 1200.0)), 1.0);";
    let image = gpu.run(&mut chain, size, half);
    let first = |channel: usize| image[36 * 1280..37 * 1280].iter().position(|p| p[channel] > 127).unwrap();
    assert!(first(0) < first(1) && first(1) < first(2), "{} {} {}", first(0), first(1), first(2));
    assert_eq!(first(1), 1200);
    let centre = gpu.run(&mut chain, size, "return vec4<f32>(vec3<f32>(select(0.0, 1.0, pos.x > 640.0)), 1.0);");
    assert!(centre[36 * 1280..37 * 1280].iter().all(|p| p[0] == p[1] && p[1] == p[2]));
}

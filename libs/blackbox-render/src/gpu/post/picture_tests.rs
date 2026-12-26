//! The picture step: its place in the chain, its parameters and what it does to a picture.

use super::{Gpu, near, validate};
use crate::gpu::post::picture::{self, NAME};
use blackbox_gfx::{Antialiasing, PictureGrade, PictureLook, PostSettings, Tonemap};

const SIZE: (u32, u32) = (16, 16);
const LOOKS: [PictureLook; 3] = [PictureLook::Natural, PictureLook::Modern, PictureLook::Film];

fn with(look: PictureLook, strength: f32) -> PostSettings {
    PostSettings { picture: PictureGrade { look, strength, brighter_nights: false }, ..PostSettings::default() }
}

fn grey(value: f32) -> String {
    format!("return vec4<f32>(vec3<f32>({value:?}),1.0);")
}

#[test]
fn the_picture_shader_and_uniform_validate() {
    let module = validate("picture", &picture::source());
    assert_eq!(module.entry_points.len(), 2);
    let uniform = module.global_variables.iter().find(|(_, g)| g.space == wgpu::naga::AddressSpace::Uniform).unwrap().1;
    assert_eq!(module.types[uniform.ty].inner.size(module.to_ctx()), 32);
}

#[test]
fn nights_are_lifted_only_when_asked_and_a_look_brings_the_flash() {
    let nights = PictureGrade { brighter_nights: true, ..Default::default() };
    let lift = |grade, night| picture::params(grade, false, night, 1.4).a[3];
    assert_eq!([lift(nights, 0.0), lift(nights, 0.5), lift(nights, 2.0)], [0.0, 0.5, 1.0]);
    let look = with(PictureLook::Film, 1.0).picture;
    assert_eq!(lift(look, 1.0), 0.0);
    // The colour treatment brings the flash itself, so the step adds none without a look.
    assert_eq!(picture::params(nights, false, 1.0, 1.4).b[0], 1.0);
    assert_eq!(picture::params(look, false, 1.0, 1.4).b[0], 1.4);
}

#[test]
#[ignore = "needs a Vulkan GPU"]
fn picture_vulkan() {
    let _guard = crate::gpu::test_support::serial();
    let gpu = Gpu::new(wgpu::Backends::VULKAN);

    // It stands between the scene's light and the tone mapping, and goes in and out without a rebuild.
    let around = PostSettings {
        physical_bloom: 0.3,
        tonemap: Tonemap::Aces,
        antialiasing: Antialiasing::Fxaa,
        ..PostSettings::default()
    };
    let mut chain = gpu.chain_with(around);
    assert_eq!(chain.names(), ["bloom", "tonemap", "fxaa"]);
    let on = PostSettings { picture: with(PictureLook::Film, 1.0).picture, ..around };
    assert!(!chain.keeps_highlights());
    chain.set_effects(&gpu.device, on);
    assert_eq!(chain.names(), ["bloom", NAME, "tonemap", "fxaa"]);
    assert!(chain.keeps_highlights());
    chain.set_effects(&gpu.device, PostSettings { physical_bloom: 0.0, vignette: 0.2, ..on });
    assert_eq!(chain.names(), [NAME, "tonemap", "vignette", "fxaa"]);
    chain.set_effects(&gpu.device, around);
    assert_eq!(chain.names(), ["bloom", "tonemap", "fxaa"]);

    let shown = |settings, body: &str, night| {
        gpu.run_at(&mut gpu.chain_with(settings), SIZE, body, 0.0, night)[SIZE.0 as usize * 8 + 8]
    };
    for look in LOOKS {
        // Brighter light is never shown darker, and what is above white is still told apart from white.
        let greys = [0.0, 0.1, 0.3, 0.5, 0.8, 1.0, 1.5, 2.5].map(|value| shown(with(look, 1.0), &grey(value), 0.0)[1]);
        assert!(greys.windows(2).all(|pair| pair[0] < pair[1]), "{look:?}: {greys:?}");
        assert_eq!(greys[0], 0, "{look:?}");
        // A police light keeps its colour however bright it is.
        let red = shown(with(look, 1.0), "return vec4<f32>(2.0,0.2,0.2,1.0);", 0.0);
        assert!(red[0] > 200 && red[1] < 140 && red[2] < 140, "{look:?}: {red:?}");
        // At the lowest strengths it is all but the plain picture, cut off at white.
        let faint = shown(with(look, 0.001), &grey(1.5), 0.0);
        assert!(near(faint, [255; 4], 1), "{look:?}: {faint:?}");
    }

    // Brighter nights: nothing by day, more in the dark at night, and white stays white.
    let nights = PostSettings {
        picture: PictureGrade { brighter_nights: true, ..Default::default() },
        ..PostSettings::default()
    };
    let [day, night, lamp] =
        [(0.11, 0.0), (0.11, 1.0), (1.0, 1.0)].map(|(value, night)| shown(nights, &grey(value), night)[1]);
    assert!((day, lamp) == (28, 255) && night > 38, "day {day}, night {night}, lamp {lamp}");
}

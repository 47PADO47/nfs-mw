use blackbox_tpk::mip_level_size;

use super::*;

/// Bytes from a fixed linear congruential sequence: the same "random" artwork on every run.
fn noise(len: usize, seed: u32) -> Vec<u8> {
    let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
    (0..len)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect()
}

fn texture(format: PixelFormat, width: u32, height: u32, seed: u32) -> Texture {
    let data = noise(mip_level_size(format, width, height, 0), seed);
    Texture {
        name: "TEST".into(),
        name_hash: 1,
        width,
        height,
        mip_levels: 1,
        format,
        compression_type: 0,
        alpha_usage: AlphaUsage::None,
        alpha_sorting: false,
        alpha_blend: 0,
        flags: 0,
        tilable_uv: 0,
        data,
        palette: noise(1024, seed + 1),
    }
}

/// The composition as it was written before it ran in bands: one pass over the pixels, then a swizzle to B G R A.
pub(in crate::car::vinyl) fn reference_compose(
    texture: &Texture,
    mask: &Texture,
    remap: usize,
    colors: [[u8; 3]; 3],
) -> Vec<u8> {
    let mut rgba = decode_rgba8(texture).unwrap();
    let mask = decode_rgba8(mask).unwrap();
    for (pixel, mask) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(mask.as_chunks::<4>().0) {
        if remap > 0 {
            let weights = [pixel[0], pixel[1], pixel[2]];
            for (channel, value) in pixel[..3].iter_mut().enumerate() {
                *value = (0..remap)
                    .map(|i| u32::from(weights[i]) * u32::from(colors[i][channel]))
                    .sum::<u32>()
                    .div_ceil(255)
                    .min(255) as u8;
            }
        }
        pixel[3] = mask[0];
    }
    rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect()
}

/// The repaint as it was written before it ran in bands, then decoded for the upload: R G B A.
fn reference_painted(layer: &Texture, rgb: [u8; 3], coverage: bool) -> Vec<u8> {
    let mut data = layer.data.clone();
    for p in data.as_chunks_mut::<4>().0 {
        let a = u32::from(p[3]);
        for (i, c) in rgb.into_iter().rev().enumerate() {
            p[i] = ((u32::from(p[i]) * a + u32::from(c) * (255 - a) + 127) / 255) as u8;
        }
        p.swap(0, 2);
        if !coverage {
            p[3] = 255;
        }
    }
    data
}

const COLORS: [[u8; 3]; 3] = [[240, 30, 10], [30, 230, 60], [7, 128, 255]];

#[test]
fn a_banded_decode_equals_the_whole_decode() {
    for format in [PixelFormat::Dxt1, PixelFormat::Dxt3, PixelFormat::Dxt5, PixelFormat::Argb8888, PixelFormat::P8] {
        for (width, height) in [(64, 48), (8, 4), (36, 20), (6, 10)] {
            let t = texture(format, width, height, width + height);
            let whole = decode_rgba8(&t).unwrap();
            for bands in [1, 2, 3, 5, 16, 64] {
                assert_eq!(
                    decode_in_bands(&t, bands).as_deref(),
                    Some(&whole[..]),
                    "{format:?} {width}x{height} {bands}"
                );
            }
        }
    }
}

#[test]
fn decodable_agrees_with_the_decoder() {
    for format in [PixelFormat::Dxt1, PixelFormat::Dxt5, PixelFormat::Argb8888, PixelFormat::P8, PixelFormat::Other(7)]
    {
        let whole = texture(format, 16, 16, 3);
        let mut short = whole.clone();
        short.data.pop();
        let mut no_levels = whole.clone();
        no_levels.mip_levels = 0;
        let mut no_palette = whole.clone();
        no_palette.palette.clear();
        for t in [whole, short, no_levels, no_palette] {
            assert_eq!(decodable(&t), decode_rgba8(&t).is_some(), "{format:?} {} bytes", t.data.len());
            assert_eq!(decode(&t).is_some(), decode_rgba8(&t).is_some());
        }
    }
}

#[test]
fn the_banded_layer_and_skin_equal_the_single_pass_ones() {
    // 512 x 512 is four bands' worth of pixels, so the passes really run in bands where threads are available.
    for (format, size) in [(PixelFormat::Dxt5, 512), (PixelFormat::Dxt1, 512), (PixelFormat::Argb8888, 64)] {
        let bitmap = texture(format, size, size, 11);
        let mask = texture(PixelFormat::Dxt1, size, size, 12);
        for remap in 0..=3 {
            let template = texture(PixelFormat::Argb8888, 4, 4, 13);
            let layer = compose(&bitmap, &mask, remap, COLORS, template).unwrap();
            assert_eq!(layer.data, reference_compose(&bitmap, &mask, remap, COLORS), "{format:?} remap {remap}");
            assert_eq!((layer.width, layer.height, layer.format), (size, size, PixelFormat::Argb8888));
            assert_eq!(layer.alpha_usage, AlphaUsage::None);
            for rgb in [[10, 80, 200], [0, 0, 0], [255, 255, 255]] {
                for coverage in [false, true] {
                    assert_eq!(painted(&layer, rgb, coverage), reference_painted(&layer, rgb, coverage));
                }
            }
        }
    }
}

#[test]
fn a_mismatched_or_unsupported_vinyl_is_refused() {
    let template = texture(PixelFormat::Argb8888, 4, 4, 1);
    let bitmap = texture(PixelFormat::Dxt5, 8, 8, 2);
    let small_mask = texture(PixelFormat::Dxt1, 4, 4, 3);
    assert!(compose(&bitmap, &small_mask, 0, COLORS, template.clone()).is_err());
    let mask = texture(PixelFormat::Dxt1, 8, 8, 4);
    assert!(compose(&bitmap, &mask, 4, COLORS, template.clone()).is_err());
    let unknown = texture(PixelFormat::Other(9), 8, 8, 5);
    assert!(compose(&unknown, &mask, 0, COLORS, template).is_err());
}

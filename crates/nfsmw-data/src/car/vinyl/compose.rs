//! The pixel work of a vinyl: decoding the artwork, weighing it into the layer and painting the layer over the body
//! paint. A 4K vinyl is 16 million pixels, so each pass runs in bands over the available threads; every pixel is
//! computed as a single-threaded pass would compute it, so the result does not depend on the number of bands.

use std::num::NonZeroUsize;

use anyhow::{Context, Result, ensure};
use blackbox_tpk::{AlphaUsage, PixelFormat, Texture, decode_rgba8};

/// Fewer pixels than this per band are not worth a thread of their own.
const MIN_BAND_PIXELS: usize = 1 << 16;

/// The most threads one pass uses.
const MAX_BANDS: usize = 16;

/// How many bands a pass over `pixels` pixels is split into.
fn band_count(pixels: usize) -> usize {
    let threads = std::thread::available_parallelism().map_or(1, NonZeroUsize::get).min(MAX_BANDS);
    (pixels / MIN_BAND_PIXELS).clamp(1, threads)
}

/// Runs `f` over `data` cut into `bands` runs of whole `unit`-byte items, each with the index of its first item.
fn in_bands(data: &mut [u8], unit: usize, bands: usize, f: impl Fn(usize, &mut [u8]) + Sync) {
    let items = data.len() / unit;
    let per_band = items.div_ceil(bands.max(1)).max(1) * unit;
    if bands <= 1 || per_band >= data.len() {
        f(0, data);
        return;
    }
    std::thread::scope(|scope| {
        for (index, band) in data.chunks_mut(per_band).enumerate() {
            let f = &f;
            scope.spawn(move || f(index * per_band / unit, band));
        }
    });
}

/// Whether [`decode_rgba8`] decodes `t`: a supported format with the whole first mip level present. Checked without
/// decoding a pixel.
pub(super) fn decodable(t: &Texture) -> bool {
    !matches!(t.format, PixelFormat::Other(_)) && t.mip(0).is_some()
}

/// [`decode_rgba8`] of `t`, with a big block-compressed texture decoded in bands of block rows on several threads.
pub(super) fn decode(t: &Texture) -> Option<Vec<u8>> {
    decode_in_bands(t, band_count(t.width as usize * t.height as usize))
}

/// [`decode_rgba8`] of `t` in `bands` bands. Blocks decode on their own, so a band of block rows decodes to the same
/// pixels as those rows of the whole texture.
fn decode_in_bands(t: &Texture, bands: usize) -> Option<Vec<u8>> {
    let block = match t.format {
        PixelFormat::Dxt1 | PixelFormat::Dxt3 | PixelFormat::Dxt5 => t.format.block_bytes(),
        _ => None,
    };
    let Some(block) = block.filter(|_| bands > 1 && t.width.is_multiple_of(4) && t.height.is_multiple_of(4)) else {
        return decode_rgba8(t);
    };
    let level = t.mip(0)?;
    let (width, block_rows) = (t.width as usize, t.height as usize / 4);
    let rows_per_band = block_rows.div_ceil(bands).max(1);
    let source_band = rows_per_band * width / 4 * block;
    let output_band = rows_per_band * 4 * width * 4;
    let mut rgba = vec![0u8; width * t.height as usize * 4];
    let failed = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|scope| {
        for (source, output) in level.chunks(source_band).zip(rgba.chunks_mut(output_band)) {
            let failed = &failed;
            scope.spawn(move || {
                let rows = (output.len() / (width * 4)) as u32;
                let band = Texture { height: rows, mip_levels: 1, data: source.to_vec(), ..texture_header(t) };
                match decode_rgba8(&band) {
                    Some(pixels) if pixels.len() == output.len() => output.copy_from_slice(&pixels),
                    _ => failed.store(true, std::sync::atomic::Ordering::Relaxed),
                }
            });
        }
    });
    match failed.into_inner() {
        true => None,
        false => Some(rgba),
    }
}

/// The vinyl layer: the bitmap weighed into `remap` colour channels (0 keeps the bitmap's own colours), with the mask as
/// opacity, written over `layer`, a texture to take the result.
pub(in crate::car) fn compose(
    texture: &Texture,
    mask: &Texture,
    remap: usize,
    colors: [[u8; 3]; 3],
    mut layer: Texture,
) -> Result<Texture> {
    ensure!(texture.width == mask.width && texture.height == mask.height, "vinyl/mask dimensions differ");
    let mut pixels = decode(texture).context("vinyl pixels cannot be decoded")?;
    let mask = decode(mask).context("vinyl mask cannot be decoded")?;
    ensure!(remap <= 3, "vinyl uses unsupported color weights");
    // The weighed RGB, then the mask's red as alpha, stored as B G R A in place of the decoded R G B A.
    in_bands(&mut pixels, 4, band_count(mask.len() / 4), |first, band| {
        let mask = &mask[first * 4..];
        for (pixel, mask) in band.as_chunks_mut::<4>().0.iter_mut().zip(mask.as_chunks::<4>().0) {
            let mut rgb = [pixel[0], pixel[1], pixel[2]];
            if remap > 0 {
                let weights = rgb;
                for (channel, value) in rgb.iter_mut().enumerate() {
                    *value = (0..remap)
                        .map(|i| u32::from(weights[i]) * u32::from(colors[i][channel]))
                        .sum::<u32>()
                        .div_ceil(255)
                        .min(255) as u8;
                }
            }
            *pixel = [rgb[2], rgb[1], rgb[0], mask[0]];
        }
    });
    layer.width = texture.width;
    layer.height = texture.height;
    layer.data = pixels;
    layer.alpha_usage = AlphaUsage::None;
    layer.format = PixelFormat::Argb8888;
    Ok(layer)
}

/// The body skin of `layer` (B G R A) over paint `rgb`, as R G B A: the layer blended by its alpha over the paint. The
/// skin is opaque, or with `coverage` keeps the layer's alpha beside the blended colour.
pub(super) fn painted(layer: &Texture, rgb: [u8; 3], coverage: bool) -> Vec<u8> {
    let mut data = vec![0u8; layer.data.len()];
    in_bands(&mut data, 4, band_count(layer.data.len() / 4), |first, band| {
        let source = &layer.data[first * 4..];
        for (p, s) in band.as_chunks_mut::<4>().0.iter_mut().zip(source.as_chunks::<4>().0) {
            let a = u32::from(s[3]);
            let over = |s: u8, c: u8| ((u32::from(s) * a + u32::from(c) * (255 - a) + 127) / 255) as u8;
            let alpha = if coverage { s[3] } else { 255 };
            *p = [over(s[2], rgb[0]), over(s[1], rgb[1]), over(s[0], rgb[2]), alpha];
        }
    });
    data
}

/// `t` without its pixels and palette.
fn texture_header(t: &Texture) -> Texture {
    Texture {
        name: t.name.clone(),
        name_hash: t.name_hash,
        width: t.width,
        height: t.height,
        mip_levels: t.mip_levels,
        format: t.format,
        compression_type: t.compression_type,
        alpha_usage: t.alpha_usage,
        alpha_sorting: t.alpha_sorting,
        alpha_blend: t.alpha_blend,
        flags: t.flags,
        tilable_uv: t.tilable_uv,
        data: Vec::new(),
        palette: t.palette.clone(),
    }
}

#[cfg(test)]
#[path = "compose_tests.rs"]
pub(super) mod tests;

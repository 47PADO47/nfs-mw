//! Xenos 2D tiling in units of pixels (ARGB) or 4x4 blocks (BC). See docs/formats/xbox-art.md.

use anyhow::{Context, Result, ensure};
use blackbox_tpk::{self as tpk, Level, PixelFormat};

fn tiled(x: usize, y: usize, pitch: usize, bytes: usize) -> usize {
    let tile = (y / 32 * pitch.div_ceil(32) + x / 32) * 128 * bytes;
    let spread = |v: usize| (v / 16) * 32 + v % 16;
    let inner = spread((y & 6) * 4 * bytes) + spread((x & 7) * bytes) + (y & 8) * 8 * bytes + (y & 1) * 16;
    let address = tile + inner;
    let bank = ((y & 8) / 4 + x / 8) % 4;
    (address / 512) * 4096 + (address & 448) * 4 + (address & 63) + (y & 16) * 128 + bank * 64
}

fn linear(input: &[u8], width: usize, height: usize, bytes: usize, skip: usize) -> Result<Vec<u8>> {
    let mut output = Vec::with_capacity(width * height * bytes);
    for y in 0..height {
        for x in skip..skip + width {
            let at = tiled(x, y, width, bytes);
            output.extend_from_slice(input.get(at..at + bytes).context("Short tiled image")?);
        }
    }
    Ok(output)
}

pub fn argb(mut pixels: Vec<u8>, meta: &[u8]) -> Result<Vec<u8>> {
    let dimensions = u32::from_le_bytes(meta[68..72].try_into()?);
    let code = u32::from_le_bytes(meta[144..148].try_into()?);
    match (code, dimensions, meta[78]) {
        (0x1828_0086, 0x0400_0400, 1) if pixels.len() == 4 * 1024 * 1024 => {}
        (0x1828_0086, 0x0200_0400, 1) if pixels.len() == 4 * 1024 * 512 => {}
        (0x1828_0186, 0x0100_0100, 5) => {
            let mut input = pixels.as_slice();
            let mut out = Vec::new();
            for side in [256usize, 128, 64, 32, 16] {
                let (mip, rest) = input.split_at_checked(side.max(32).pow(2) * 4).context("Short sky mip")?;
                // The last 16x16 level starts in the right half of its tile.
                out.extend(linear(mip, side, side, 4, usize::from(side == 16) * 16)?);
                input = rest;
            }
            ensure!(input.is_empty(), "Unexpected sky mip data");
            pixels = out;
        }
        _ => anyhow::bail!("Unexpected Xbox pixel layout"),
    }
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.reverse();
    }
    Ok(pixels)
}

pub fn dds(data: &[u8], width: u32, height: u32, format: PixelFormat) -> Result<Vec<u8>> {
    let mut top = linear(
        data,
        width as usize / 4,
        height as usize / 4,
        format.block_bytes().context("Unsupported DDS format")?,
        0,
    )?;
    for pair in top.as_chunks_mut::<2>().0 {
        pair.swap(0, 1);
    }
    let mut dds = vec![0; 128];
    dds[..4].copy_from_slice(b"DDS ");
    for (at, value) in [
        (4, 124),
        (8, 0x81007),
        (12, height),
        (16, width),
        (20, top.len() as u32),
        (28, 1),
        (76, 32),
        (80, 4),
        (84, format.to_d3d()),
        (108, 0x1000),
    ] {
        dds[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    dds.extend(top);
    // Keep the authored top level intact and generate the rest in the same BC format.
    let texture = tpk::read_dds("world", &dds)?;
    let mut level = Level { width, height, rgba: tpk::decode_rgba8(&texture).context("Cannot decode world texture")? };
    let count = tpk::full_mip_count(width, height);
    for _ in 1..count {
        level = tpk::halve(&level);
        dds.extend(tpk::encode_level(format, &level).context("Cannot encode world mip")?);
    }
    dds[8..12].copy_from_slice(&0xa1007u32.to_le_bytes());
    dds[28..32].copy_from_slice(&count.to_le_bytes());
    dds[108..112].copy_from_slice(&0x401008u32.to_le_bytes());
    Ok(dds)
}

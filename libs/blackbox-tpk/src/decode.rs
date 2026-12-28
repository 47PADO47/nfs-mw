//! CPU decoding to RGBA8, for previews and for GPUs/backends without BC support.

use crate::{PixelFormat, Texture};

/// Byte size of one mip level (0 = largest).
pub fn mip_level_size(format: PixelFormat, width: u32, height: u32, level: u32) -> usize {
    let w = (width >> level).max(1) as usize;
    let h = (height >> level).max(1) as usize;
    match format {
        PixelFormat::Dxt1 | PixelFormat::Dxt3 | PixelFormat::Dxt5 => {
            w.div_ceil(4) * h.div_ceil(4) * format.block_bytes().unwrap_or(0)
        }
        PixelFormat::Argb8888 => w * h * 4,
        PixelFormat::P8 => w * h,
        PixelFormat::Other(_) => 0,
    }
}

/// Decode mip level 0 to tightly packed RGBA8. `None` for unsupported formats or
/// short data.
pub fn decode_rgba8(t: &Texture) -> Option<Vec<u8>> {
    decode_mip_rgba8(t, 0)
}

/// Decode mip level 0 like [`decode_rgba8`], but read DXT1 as DXT1 with one-bit alpha: a block in the three-colour
/// mode has transparent texels. Textures authored with transparent DXT1 (the converted 2012 liveries) need this; a
/// stock 2005 DXT1 texture is opaque and uses [`decode_rgba8`].
pub fn decode_rgba8_cutout(t: &Texture) -> Option<Vec<u8>> {
    decode_level(t, 0, true)
}

/// Decode one authored mip without copying the rest of the stored chain.
pub fn decode_mip_rgba8(t: &Texture, level: u32) -> Option<Vec<u8>> {
    decode_level(t, level, false)
}

/// One 4×4 block of the largest DXT mip, in block coordinates, row first.
/// Uses the same opaque DXT1 convention and checks the same mip as [`decode_rgba8`].
/// Ignore padding texels at the right and bottom of a partial block.
pub fn decode_dxt_block(t: &Texture, x: u32, y: u32) -> Option<[[u8; 4]; 16]> {
    let stride = t.width.div_ceil(4);
    if x >= stride || y >= t.height.div_ceil(4) {
        return None;
    }
    let size = t.format.block_bytes()?;
    let start = (y as usize * stride as usize + x as usize) * size;
    let data = t.mip(0)?.get(start..start + size)?;
    let mut pixels = [0; 16];
    match t.format {
        PixelFormat::Dxt1 => texture2ddecoder::decode_bc1(data, 4, 4, &mut pixels),
        PixelFormat::Dxt3 => texture2ddecoder::decode_bc2(data, 4, 4, &mut pixels),
        PixelFormat::Dxt5 => texture2ddecoder::decode_bc3(data, 4, 4, &mut pixels),
        _ => return None,
    }
    .ok()?;
    Some(pixels.map(rgba))
}

// texture2ddecoder writes 0xAARRGGBB words.
fn rgba(pixel: u32) -> [u8; 4] {
    let [b, g, r, a] = pixel.to_le_bytes();
    [r, g, b, a]
}

fn decode_level(t: &Texture, level: u32, cutout: bool) -> Option<Vec<u8>> {
    let (w, h) = (t.width.checked_shr(level)?.max(1) as usize, t.height.checked_shr(level)?.max(1) as usize);
    let data = t.mip(level)?;
    match t.format {
        PixelFormat::Dxt1 | PixelFormat::Dxt3 | PixelFormat::Dxt5 => {
            let mut px = vec![0u32; w * h];
            let ok = match t.format {
                PixelFormat::Dxt1 if cutout => texture2ddecoder::decode_bc1a(data, w, h, &mut px),
                PixelFormat::Dxt1 => texture2ddecoder::decode_bc1(data, w, h, &mut px),
                PixelFormat::Dxt3 => texture2ddecoder::decode_bc2(data, w, h, &mut px),
                _ => texture2ddecoder::decode_bc3(data, w, h, &mut px),
            };
            ok.ok()?;
            Some(px.into_iter().flat_map(rgba).collect())
        }
        PixelFormat::Argb8888 => Some(data.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect()),
        PixelFormat::P8 => {
            // Unconfirmed: palette entries assumed to be 4 bytes, B G R A like D3DCOLOR.
            let pal = &t.palette;
            Some(
                data.iter()
                    .flat_map(|&i| {
                        let o = usize::from(i) * 4;
                        match pal.get(o..o + 4) {
                            Some(p) => [p[2], p[1], p[0], p[3]],
                            None => [255, 0, 255, 255],
                        }
                    })
                    .collect(),
            )
        }
        PixelFormat::Other(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(mip_level_size(PixelFormat::Dxt1, 256, 256, 0), 32768);
        assert_eq!(mip_level_size(PixelFormat::Dxt3, 256, 256, 0), 65536);
        assert_eq!(mip_level_size(PixelFormat::Dxt1, 8, 8, 3), 8); // 1x1 still one block
        assert_eq!(mip_level_size(PixelFormat::Argb8888, 4, 2, 0), 32);
    }

    fn dxt1(data: Vec<u8>) -> Texture {
        Texture {
            name: "T".into(),
            name_hash: 0,
            width: 4,
            height: 4,
            mip_levels: 1,
            format: PixelFormat::Dxt1,
            compression_type: 0,
            alpha_usage: crate::AlphaUsage::None,
            alpha_sorting: false,
            alpha_blend: 0,
            flags: 0,
            tilable_uv: 0,
            data,
            palette: Vec::new(),
        }
    }

    #[test]
    fn block_samples_match_the_full_mip_including_partial_edges() {
        for format in [PixelFormat::Dxt1, PixelFormat::Dxt3, PixelFormat::Dxt5] {
            let size = mip_level_size(format, 11, 6, 0);
            let data = (0..size).map(|i| (i * 43 + 19) as u8).collect();
            let mut t = Texture { width: 11, height: 6, format, ..dxt1(data) };
            let full = decode_rgba8(&t).unwrap();
            for y in 0..6 {
                for x in 0..11 {
                    let block = decode_dxt_block(&t, x / 4, y / 4).unwrap();
                    let offset = ((y * 11 + x) * 4) as usize;
                    assert_eq!(block[((y % 4) * 4 + x % 4) as usize], full[offset..offset + 4]);
                }
            }
            assert!(decode_dxt_block(&t, 3, 0).is_none());
            assert!(decode_dxt_block(&t, 0, 2).is_none());
            t.data.pop();
            assert!(decode_dxt_block(&t, 0, 0).is_none());
        }
    }

    #[test]
    fn the_cutout_decode_makes_transparent_dxt1_texels_clear_and_the_plain_one_does_not() {
        // Colour0 below colour1: the three-colour mode, where index 3 is transparent; every texel uses it.
        let t = dxt1(vec![0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
        assert!(decode_dxt_block(&t, 0, 0).unwrap().iter().all(|p| p[3] == 255));
        assert!(decode_rgba8_cutout(&t).unwrap().chunks(4).all(|p| p[3] == 0));
        assert!(decode_rgba8(&t).unwrap().chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn argb_is_swizzled() {
        let t = Texture {
            name: String::new(),
            name_hash: 0,
            width: 1,
            height: 1,
            mip_levels: 1,
            format: PixelFormat::Argb8888,
            compression_type: 32,
            alpha_usage: crate::AlphaUsage::None,
            alpha_sorting: false,
            alpha_blend: 0,
            flags: 0,
            tilable_uv: 0,
            data: vec![1, 2, 3, 4],
            palette: Vec::new(),
        };
        assert_eq!(decode_rgba8(&t).unwrap(), [3, 2, 1, 4]);
    }
}

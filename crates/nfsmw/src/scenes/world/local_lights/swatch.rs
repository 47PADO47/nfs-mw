//! A tiny copy of a texture, to know what colour the light of a window or a sign has.
use blackbox_tpk::{Texture, decode_dxt_block, decode_mip_rgba8, mip_level_size};
use glam::{Vec2, Vec4};

const SIDE: usize = 8;
/// A stored level this small is averaged; a texture without one is sampled block by block.
const SMALL: u32 = 64;
/// Points read along each side of a rectangle.
const POINTS: usize = 6;

#[derive(Clone, Debug)]
pub(in crate::scenes::world) struct Swatch([[u8; 4]; SIDE * SIDE]);

impl Swatch {
    #[cfg(test)]
    pub(super) fn plain(pixel: [u8; 4]) -> Self {
        Self([pixel; SIDE * SIDE])
    }

    /// `None` for a texture whose pixels cannot be read cheaply.
    pub(in crate::scenes::world) fn of(texture: &Texture) -> Option<Self> {
        let large = texture.width.max(texture.height).max(1);
        let level = (0..texture.mip_levels).find(|level| large >> level <= SMALL);
        match level {
            Some(level) => Self::averaged(texture, level),
            None => Self::sampled(texture),
        }
    }

    fn averaged(texture: &Texture, level: u32) -> Option<Self> {
        let (w, h) = ((texture.width >> level).max(1) as usize, (texture.height >> level).max(1) as usize);
        if mip_level_size(texture.format, texture.width, texture.height, level) == 0 {
            return None;
        }
        let pixels = decode_mip_rgba8(texture, level)?;
        let (pixels, _) = pixels.as_chunks::<4>();
        if pixels.len() < w * h {
            return None;
        }
        Some(Self(std::array::from_fn(|i| {
            let span = |at: usize, size: usize| at * size / SIDE..((at + 1) * size).div_ceil(SIDE);
            let rows = span(i / SIDE, h);
            mean(rows.flat_map(|y| span(i % SIDE, w).map(move |x| pixels[y * w + x])))
        })))
    }

    fn sampled(texture: &Texture) -> Option<Self> {
        let blocks = [texture.width.div_ceil(4), texture.height.div_ceil(4)];
        let mut cells = [[0; 4]; SIDE * SIDE];
        for (i, cell) in cells.iter_mut().enumerate() {
            let at = |index: usize, count: u32| (2 * index as u32 + 1) * count / (2 * SIDE as u32);
            *cell = mean(decode_dxt_block(texture, at(i % SIDE, blocks[0]), at(i / SIDE, blocks[1]))?.into_iter());
        }
        Some(Self(cells))
    }

    /// The mean of `value` over the rectangle between two texture coordinates; the texture repeats.
    pub(super) fn mean(&self, low: Vec2, high: Vec2, value: impl Fn(Vec4) -> Vec4) -> Vec4 {
        let mut sum = Vec4::ZERO;
        for i in 0..POINTS * POINTS {
            let step = Vec2::new((i % POINTS) as f32 + 0.5, (i / POINTS) as f32 + 0.5) / POINTS as f32;
            let cell = ((low + (high - low) * step).rem_euclid(Vec2::ONE) * SIDE as f32).as_uvec2();
            let last = SIDE - 1;
            let pixel = self.0[(cell.y as usize).min(last) * SIDE + (cell.x as usize).min(last)];
            sum += value(Vec4::from_array(pixel.map(f32::from)) / 255.0);
        }
        sum / (POINTS * POINTS) as f32
    }
}

fn mean(pixels: impl Iterator<Item = [u8; 4]>) -> [u8; 4] {
    let mut sum = [0u32; 4];
    let mut count = 0;
    for pixel in pixels {
        sum.iter_mut().zip(pixel).for_each(|(sum, value)| *sum += u32::from(value));
        count += 1;
    }
    sum.map(|sum| (sum / u32::max(count, 1)) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use blackbox_tpk::{AlphaUsage, PixelFormat};

    #[test]
    fn a_rectangle_reads_its_own_part_of_the_texture() {
        // Stored as blue, green, red, alpha.
        let data = (0..64 * 64).flat_map(|i| if i % 64 < 32 { [0, 0, 200, 255] } else { [100, 0, 0, 0] }).collect();
        let texture = Texture {
            name: "A".into(),
            name_hash: 1,
            width: 64,
            height: 64,
            mip_levels: 1,
            format: PixelFormat::Argb8888,
            compression_type: 0x20,
            alpha_usage: AlphaUsage::None,
            alpha_sorting: false,
            alpha_blend: 0,
            flags: 0,
            tilable_uv: 0,
            data,
            palette: Vec::new(),
        };
        let swatch = Swatch::of(&texture).unwrap();
        let red = swatch.mean(Vec2::ZERO, Vec2::new(0.5, 1.0), |v| v);
        let blue = swatch.mean(Vec2::new(1.5, 0.0), Vec2::new(2.0, 1.0), |v| v);
        assert!(red.x > 0.7 && red.z == 0.0 && red.w == 1.0, "{red}");
        assert!(blue.z > 0.35 && blue.x == 0.0 && blue.w == 0.0, "{blue}");
    }
}

//! The launcher's icon, drawn from a few lines: an amber M that leans as the menu does, over dark ink, with the striped edge of the
//! launcher's warnings below it. `build.rs` puts it in the program for Windows; the window shows the same one.

/// The sizes Windows picks from.
#[allow(dead_code, reason = "only the build script makes the file")]
pub const SIZES: [usize; 7] = [16, 20, 24, 32, 48, 64, 256];

const AMBER: [f32; 3] = [255.0, 184.0, 34.0];
const EMBER: [f32; 3] = [240.0, 112.0, 24.0];
const EDGE: [f32; 3] = [58.0, 71.0, 86.0];
const TOP: [f32; 3] = [27.0, 35.0, 46.0];
const BOTTOM: [f32; 3] = [9.0, 12.0, 17.0];
/// How far the letter leans, per unit of height.
const LEAN: f32 = 0.24;
/// Samples along each side of a pixel.
const SAMPLES: usize = 6;

/// `size` rows of `size` pixels: red, green, blue, alpha.
pub fn draw(size: usize) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(size * size * 4);
    for index in 0..size * size {
        let mut sum = [0.0f32; 4];
        for sample in 0..SAMPLES * SAMPLES {
            let place = |pixel: usize, part: usize| (pixel as f32 + (part as f32 + 0.5) / SAMPLES as f32) / size as f32;
            let at = (place(index % size, sample % SAMPLES), place(index / size, sample / SAMPLES));
            if let Some(colour) = colour(at.0, at.1, size) {
                sum = [sum[0] + colour[0], sum[1] + colour[1], sum[2] + colour[2], sum[3] + 1.0];
            }
        }
        let covered = sum[3].max(1.0);
        pixels.extend([sum[0] / covered, sum[1] / covered, sum[2] / covered].map(|part| part.round() as u8));
        pixels.push((sum[3] * 255.0 / (SAMPLES * SAMPLES) as f32).round() as u8);
    }
    pixels
}

fn mix(from: [f32; 3], to: [f32; 3], part: f32) -> [f32; 3] {
    std::array::from_fn(|at| from[at] + (to[at] - from[at]) * part.clamp(0.0, 1.0))
}

/// The colour at a place in the unit square; `None` outside the tile.
fn colour(x: f32, y: f32, size: usize) -> Option<[f32; 3]> {
    let small = size < 48;
    let rim = if small { 0.0 } else { 0.03 };
    let inside = tile(x, y, rim)?;
    // The stripes need room; a small icon is all letter.
    let (top, bottom) = if small { (0.17, 0.83) } else { (0.19, 0.68) };
    let along = x + (y - (top + bottom) / 2.0) * LEAN;
    if letter(along, (y - top) / (bottom - top), small) {
        return Some(mix(AMBER, EMBER, (along - 0.2) / 0.62 * 0.7 + (y - top) * 0.5));
    }
    let stripes = !small && (0.77..0.85).contains(&y) && (0.17..0.83).contains(&x);
    if stripes && (x + (y - 0.8) * 0.9).rem_euclid(0.11) < 0.062 {
        return Some(mix(AMBER, EMBER, x));
    }
    Some(if inside < 0.018 && !small { EDGE } else { mix(TOP, BOTTOM, y) })
}

/// How far inside the rounded tile the place is.
fn tile(x: f32, y: f32, rim: f32) -> Option<f32> {
    const ROUND: f32 = 0.15;
    let half = 0.5 - rim - ROUND;
    let (dx, dy) = ((x - 0.5).abs() - half, (y - 0.5).abs() - half);
    let out = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0);
    (out <= ROUND).then_some(ROUND - out)
}

/// Whether the place is in the M, `down` from 0 at its top to 1 at its foot.
fn letter(x: f32, down: f32, small: bool) -> bool {
    let stem = if small { 0.15 } else { 0.13 };
    let (left, right) = (0.17, 0.83);
    if !(0.0..=1.0).contains(&down) || !(left..=right).contains(&x) {
        return false;
    }
    let from_side = (x - left).min(right - x);
    if from_side < stem {
        return true;
    }
    // The two strokes that meet in the middle.
    let high = (from_side - stem * 0.45) / (0.33 - stem * 0.45) * 0.52 - 0.06;
    (high..high + 0.40).contains(&down)
}

/// The icon in every size, as a Windows icon file.
#[allow(dead_code, reason = "only the build script makes the file")]
pub fn file() -> Vec<u8> {
    let images = SIZES.map(|size| (size, bitmap(size)));
    let mut file = Vec::new();
    [0u16, 1, SIZES.len() as u16].iter().for_each(|word| file.extend(word.to_le_bytes()));
    let mut offset = 6 + 16 * SIZES.len();
    for (size, image) in &images {
        // 256 is written as 0.
        file.extend([*size as u8, *size as u8, 0, 0, 1, 0, 32, 0]);
        file.extend((image.len() as u32).to_le_bytes());
        file.extend((offset as u32).to_le_bytes());
        offset += image.len();
    }
    images.into_iter().for_each(|(_, image)| file.extend(image));
    file
}

/// One size: a header, the pixels from the bottom row up, and a mask that hides nothing, since the pixels have their own alpha.
#[allow(dead_code, reason = "only the build script makes the file")]
fn bitmap(size: usize) -> Vec<u8> {
    let mask = size.div_ceil(32) * 4 * size;
    let mut image = Vec::with_capacity(40 + size * size * 4 + mask);
    [40, size as u32, size as u32 * 2].iter().for_each(|word| image.extend(word.to_le_bytes()));
    image.extend([1, 0, 32, 0]);
    image.extend([0; 24]);
    for row in draw(size).chunks_exact(size * 4).rev() {
        row.as_chunks::<4>().0.iter().for_each(|pixel| image.extend([pixel[2], pixel[1], pixel[0], pixel[3]]));
    }
    image.resize(image.len() + mask, 0);
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_file_points_at_every_size_it_holds() {
        let file = file();
        let number = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize;
        for (index, size) in SIZES.into_iter().enumerate() {
            let entry = 6 + 16 * index;
            let (length, offset) = (number(entry + 8), number(entry + 12));
            assert_eq!((number(offset), number(offset + 4), number(offset + 8)), (40, size, size * 2));
            assert!(offset + length <= file.len());
        }
        let picture = draw(32);
        assert_eq!(picture.len(), 32 * 32 * 4);
        assert_eq!(picture[3], 0, "the corners are round");
        assert_eq!(picture[(16 * 32 + 16) * 4 + 3], 255);
    }
}

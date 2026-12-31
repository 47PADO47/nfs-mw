//! The game's icon, drawn from a few lines: black leaning letters on the HUD's amber, over torn ink. It is our own
//! drawing, so the original's icon stays out of the program. `build.rs` puts it in the executable for Windows; the window
//! shows the same one.

const TOP: [f32; 3] = [255.0, 190.0, 52.0];
const BOTTOM: [f32; 3] = [240.0, 130.0, 16.0];
const INK: [f32; 3] = [15.0, 15.0, 17.0];
/// How far the letters lean, per unit of height.
const LEAN: f32 = 0.20;
/// Samples along each side of a pixel.
const SAMPLES: usize = 5;

/// `size` rows of `size` pixels: red, green, blue, alpha.
pub fn draw(size: usize) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(size * size * 4);
    for index in 0..size * size {
        let mut sum = [0.0f32; 4];
        for sample in 0..SAMPLES * SAMPLES {
            let place = |pixel: usize, part: usize| (pixel as f32 + (part as f32 + 0.5) / SAMPLES as f32) / size as f32;
            let (x, y) = (place(index % size, sample % SAMPLES), place(index / size, sample / SAMPLES));
            if in_tile(x, y) {
                let colour = colour(x, y, size < 96);
                sum = [sum[0] + colour[0], sum[1] + colour[1], sum[2] + colour[2], sum[3] + 1.0];
            }
        }
        let covered = sum[3].max(1.0);
        pixels.extend([sum[0] / covered, sum[1] / covered, sum[2] / covered].map(|part| part.round() as u8));
        pixels.push((sum[3] * 255.0 / (SAMPLES * SAMPLES) as f32).round() as u8);
    }
    pixels
}

/// The rounded tile in the unit square.
fn in_tile(x: f32, y: f32) -> bool {
    const ROUND: f32 = 0.16;
    let past = |place: f32| ((place - 0.5).abs() - (0.5 - ROUND)).max(0.0);
    past(x).hypot(past(y)) <= ROUND
}

/// The colour at a place in the tile. A `small` icon has larger letters and no wear, which would only blur it.
fn colour(x: f32, y: f32, small: bool) -> [f32; 3] {
    let (top, bottom, side) = if small { (0.15, 0.74, 0.08) } else { (0.18, 0.68, 0.13) };
    let down = (y - top) / (bottom - top);
    let along = (x + (y - (top + bottom) / 2.0) * LEAN - side) / (1.0 - 2.0 * side);
    // The torn edge of the ink: a slow wave with finer and finer teeth.
    let edge = if small {
        0.85
    } else {
        0.80 + 0.11 * (layers(x * 6.0, 3.0) - 0.5) + 0.03 * (layers(x * 60.0, y * 60.0) - 0.5)
    };
    if y > edge || letters(along, down) && (small || !worn(x, y)) {
        return INK;
    }
    let shade = (y * 0.85 + if small { 0.0 } else { 0.45 * (layers(x * 3.0, y * 3.0) - 0.5) }).clamp(0.0, 1.0);
    std::array::from_fn(|at| TOP[at] + (BOTTOM[at] - TOP[at]) * shade)
}

/// Dry streaks where the brush ran out of ink, along the lean of the letters.
fn worn(x: f32, y: f32) -> bool {
    layers(x * 4.0 + y * 1.4, y * 46.0) > 0.77 - 0.09 * x
}

/// Whether the place is in one of the letters: `x` from 0 to 1 over both, `down` from their top to their foot.
fn letters(x: f32, down: f32) -> bool {
    const M: f32 = 0.485;
    const W: f32 = 0.515;
    if !(0.0..=1.0).contains(&down) || !(0.0..=1.0).contains(&x) {
        return false;
    }
    match x {
        x if x <= M => m((x / M - 0.5).abs(), down),
        x if x >= W => w(((x - W) / (1.0 - W) - 0.5).abs(), down),
        _ => false,
    }
}

/// The M, `out` from 0 in its middle to 0.5 at its sides.
fn m(out: f32, down: f32) -> bool {
    let from_side = 0.5 - out;
    from_side < 0.25 || (0.06 + 0.36 * down..0.30 + 0.36 * down).contains(&from_side)
}

/// The W, which narrows to its foot.
fn w(out: f32, down: f32) -> bool {
    let from_side = 0.5 - out;
    (0.11 * down..0.25 + 0.06 * down).contains(&from_side)
        || (0.42 - 0.20 * down..0.62 - 0.21 * down).contains(&from_side)
}

/// Smooth noise from 0 to 1 in four layers.
fn layers(x: f32, y: f32) -> f32 {
    let (mut sum, mut all, mut weight, mut scale) = (0.0, 0.0, 1.0, 1.0);
    for _ in 0..4 {
        sum += weight * noise(x * scale, y * scale);
        all += weight;
        weight *= 0.55;
        scale *= 2.0;
    }
    sum / all
}

fn noise(x: f32, y: f32) -> f32 {
    let corner = |across: f32, down: f32| {
        let mut bits = (x.floor() + across) as u32 ^ ((y.floor() + down) as u32).wrapping_mul(0x9E37_79B1);
        bits = (bits ^ (bits >> 15)).wrapping_mul(0x85EB_CA6B);
        bits = (bits ^ (bits >> 13)).wrapping_mul(0xC2B2_AE35);
        ((bits ^ (bits >> 16)) & 0xFFFF) as f32 / 65535.0
    };
    let ease = |part: f32| part * part * (3.0 - 2.0 * part);
    let (across, down) = (ease(x.fract()), ease(y.fract()));
    let row = |at: f32| corner(0.0, at) + (corner(1.0, at) - corner(0.0, at)) * across;
    row(0.0) + (row(1.0) - row(0.0)) * down
}

#[cfg(test)]
mod tests {
    use super::draw;

    #[test]
    fn every_size_is_an_opaque_tile_with_round_corners_and_dark_letters() {
        for size in [16, 32, 256] {
            let picture = draw(size);
            let pixel = |x: usize, y: usize| &picture[(y * size + x) * 4..][..4];
            assert_eq!(picture.len(), size * size * 4);
            assert!(pixel(0, 0)[3] < 64, "the corners are round");
            assert_eq!(pixel(size / 2, size / 16)[3], 255);
            assert!(pixel(size / 2, size / 16)[0] > 200, "amber above the letters");
            assert!((0..size).any(|x| pixel(x, size * 2 / 5)[0] < 60), "a letter crosses the middle");
        }
    }
}

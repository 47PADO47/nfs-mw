//! The exact sRGB decode of the game's display-authored colours; the target encodes them back to the same bytes.

pub fn linear_rgb(gamma: [f32; 3]) -> [f32; 3] {
    gamma.map(|c| match c <= 0.04045 {
        true => c / 12.92,
        false => ((c + 0.055) / 1.055).powf(2.4),
    })
}

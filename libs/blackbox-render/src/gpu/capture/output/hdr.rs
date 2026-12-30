//! Convert the two display transports to sRGB for a normal PNG and clipboard image.
use wgpu::TextureFormat;

pub(super) fn sdr(bytes: &[u8], row: u32, (width, height): (u32, u32), format: TextureFormat, white: f32) -> Vec<u8> {
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    let lines = bytes.chunks_exact(row as usize).take(height as usize);
    let scale = 1.0 / white.max(1.0);
    if format == TextureFormat::Rgba16Float {
        for line in lines {
            for p in line.as_chunks::<8>().0.iter().take(width as usize) {
                let rgb =
                    std::array::from_fn(|i| half::f16::from_le_bytes([p[2 * i], p[2 * i + 1]]).to_f32() * 80.0 * scale);
                out.extend(pixel(rgb));
            }
        }
        return out;
    }
    // Invert fg_hdr10.wgsl. Decode the ten-bit PQ values once, then convert BT.2020 to BT.709.
    let pq: [f32; 1024] = std::array::from_fn(|i| {
        let p = (i as f32 / 1023.0).powf(32.0 / 2523.0);
        let l = (p - 3424.0 / 4096.0).max(0.0) / (2413.0 / 128.0 - 2392.0 / 128.0 * p);
        l.powf(16384.0 / 2610.0) * 10000.0 * scale
    });
    for line in lines {
        for p in line.as_chunks::<4>().0.iter().take(width as usize) {
            let code = u32::from_le_bytes(*p) as usize;
            let [r, g, b] = [0, 10, 20].map(|shift| pq[(code >> shift) & 1023]);
            out.extend(pixel([
                1.66049 * r - 0.58764 * g - 0.07285 * b,
                -0.12455 * r + 1.1329 * g - 0.00835 * b,
                -0.01815 * r - 0.10058 * g + 1.11873 * b,
            ]));
        }
    }
    out
}

// Keep midtones and roll highlights above 75% of scene white toward display white together.
fn pixel(rgb: [f32; 3]) -> [u8; 4] {
    let peak = rgb.into_iter().fold(0.75, f32::max);
    let gain = (1.0 - 0.25 / (1.0 + 4.0 * (peak - 0.75))) / peak;
    let [r, g, b] = rgb.map(|linear| {
        let v = linear.max(0.0) * gain;
        let srgb = if v <= 0.0031308 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (srgb * 255.0).round() as u8
    });
    [r, g, b, 255]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screenshot_hdr_transports_agree_on_black_gray_and_highlights() {
        let floats = [0.0, 0.5, 12.5].map(|v| half::f16::from_f32(v).to_le_bytes().repeat(4)).concat();
        let pq = [0u32, 429, 769].map(|v| (v | v << 10 | v << 20).to_le_bytes()).concat();
        let a = sdr(&floats, 24, (3, 1), TextureFormat::Rgba16Float, 203.0);
        let b = sdr(&pq, 12, (3, 1), TextureFormat::Rgb10a2Unorm, 203.0);
        assert_eq!(&a[..4], &[0, 0, 0, 255]);
        assert!((121..=125).contains(&a[4]) && a[8] >= 253);
        assert!(a.iter().zip(&b).all(|(x, y)| x.abs_diff(*y) <= 2), "{a:?} {b:?}");
    }
}

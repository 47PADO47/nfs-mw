//! Shop glyph and swatches for a mod's lighting catalog. Rasterized once by the UI texture cache.
use super::assets::Image;
use glam::Vec2;

pub(crate) const KIT: u32 = 0xe0c1_0000;
pub(crate) const SWATCH: u32 = KIT + 1;

pub(crate) fn image(hash: u32) -> Option<Image> {
    if !(KIT..SWATCH + 32).contains(&hash) {
        return None;
    }
    let catalog = crate::garage::light_kit::active()?;
    let rgb = match hash {
        KIT => [255; 3],
        _ => catalog.swatch((hash - SWATCH) as usize)?,
    };
    let mut rgba = Vec::with_capacity(128 * 128 * 4);
    for y in 0..128 {
        for x in 0..128 {
            let p = Vec2::new(x as f32 - 63.5, y as f32 - 63.5);
            let d = match hash {
                KIT => glyph(Vec2::new(p.x.abs(), p.y)),
                _ => p.length() - 39.0,
            };
            let alpha = (0.5 - d).clamp(0.0, 1.0);
            rgba.extend([rgb[0], rgb[1], rgb[2], (alpha * 255.0) as u8]);
        }
    }
    Some(Image { width: 128, height: 128, rgba, blend: 1 })
}

fn glyph(p: Vec2) -> f32 {
    let line = |x, y, u, v| {
        let a = Vec2::new(x, y);
        let b = Vec2::new(u, v) - a;
        (p - a - b * ((p - a).dot(b) / b.length_squared()).clamp(0.0, 1.0)).length()
    };
    // Front elevation, two headlamps and the light spreading below the sill.
    let roof = line(0.0, -32.0, 25.0, -32.0).min(line(25.0, -32.0, 38.0, -10.0));
    let nose = line(0.0, -10.0, 42.0, -10.0).min(line(42.0, -10.0, 42.0, 13.0)).min(line(0.0, 13.0, 42.0, 13.0));
    let tire = line(35.0, 15.0, 35.0, 20.0) - 6.0;
    let lamp = line(22.0, 1.0, 31.0, 1.0);
    let glow = line(0.0, 26.0, 19.0, 26.0).min(line(0.0, 38.0, 42.0, 38.0));
    (roof.min(nose).min(lamp).min(glow) - 3.5).min(tire)
}

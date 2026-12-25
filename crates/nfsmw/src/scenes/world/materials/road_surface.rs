//! Road materials of the enhanced road surface options (`docs/specs/road-surface-detail.md`): which diffuse textures
//! are plain asphalt and which carry painted lines, and the bundled asphalt detail field.

pub(crate) mod palmont;

use crate::modding::content::{replace, roads};
use blackbox_gfx::{RoadSurface, RoadTraits, SurfaceDetail};
use std::sync::OnceLock;

/// The road surface of a normal-mapped group drawn with the diffuse texture `hash`, and whose road it is. A road strip whose
/// replacement declares its alpha the paint mask is a masked marking (docs/specs/road-surface-detail.md, "Paint mask channel").
pub(crate) fn for_diffuse(hash: u32) -> (RoadSurface, RoadTraits) {
    let Some((painted, road)) = road_of(hash) else { return Default::default() };
    if replace::active().is_some_and(|active| active.paints_alpha(hash)) {
        return (RoadSurface::MaskedMarking, road);
    }
    match painted {
        true => (RoadSurface::Marking, road),
        false => (RoadSurface::Asphalt, road),
    }
}

/// Whether the texture is a road and has paint on it: what a mod says of it (`roads/`), else what the game knows.
fn road_of(hash: u32) -> Option<(bool, RoadTraits)> {
    if let Some(told) = roads::texture(hash) {
        return Some(told);
    }
    if let Some((painted, concrete)) = palmont::of(hash) {
        return Some((painted, RoadTraits { look: roads::PALMONT, concrete }));
    }
    (MARKING.contains(&hash) || ASPHALT.contains(&hash)).then(|| (MARKING.contains(&hash), RoadTraits::default()))
}

/// The texture a road strip's replacement names as its own shine map (`shine = "NAME"`, docs/specs/road-surface-detail.md,
/// "Paint mask channel"), used in place of the shared specular map.
pub(crate) fn shine_for(diffuse: u32) -> Option<u32> {
    road_of(diffuse)?;
    replace::active().and_then(|active| active.shine_of(diffuse))
}

// Diffuse identifiers of the `TRNS_ALL_L*_PAVEMENT*` strips (`docs/modding/road-textures.md`), as the solids name them,
// so a texture mod that replaces the pictures keeps the classification.
/// Plain asphalt: the lane strips (`_N`), the wide intersection strips (`_I`) and the `LAB` strips.
const ASPHALT: &[u32] = &[
    0x06ee3a6d, 0xd5b76c7d, 0x10f7a61e, 0x422e740e, 0xb767f1ee, 0xdb34b2a4, 0x282eef65, 0xe85b4f4f, 0x25627894,
    0xbe10f98a, 0x74c18215, 0xaa52ce6b,
];
/// Asphalt with paint: white edge lines (`_W`), yellow centre lines and hazard stripes (`_Y`), crosswalk bars (`_P`).
const MARKING: &[u32] = &[
    0xdbd32c25, 0xdbd78f2d, 0x28cd68e6, 0x28d1cbee, 0xa0405c3d, 0xb8c6da93, 0xbcd16bb4, 0xed3a98fe, 0x491d7b26,
    0x4921de2e, 0x9617b7e7, 0x961c1aef, 0x914a8455, 0x95551576, 0x97fbd9bb, 0x97fbd9bc, 0x843dae9c,
];

/// Surface slope of one height step across one texel of the bundled field, as baked (`assets/road/README.md`).
const SLOPE_PER_STEP: f32 = 0.003_010_157;
/// Perceptual roughness of one roughness step of the bundled field: a quarter of 1/255.
const ROUGHNESS_PER_STEP: f32 = 1.0 / 1020.0;

/// The bundled asphalt detail field (Poly Haven "Asphalt 03", CC0; `assets/road/README.md`), decoded once. `None`
/// when it does not decode, which leaves the renderer's flat field.
pub(crate) fn detail_field() -> Option<&'static SurfaceDetail> {
    static FIELD: OnceLock<Option<SurfaceDetail>> = OnceLock::new();
    FIELD
        .get_or_init(|| match decode(include_bytes!("../../../../../../assets/road/asphalt-detail.png")) {
            Ok(field) => Some(field),
            Err(error) => {
                log::warn!("road surface detail: {error:#}");
                None
            }
        })
        .as_ref()
}

/// A replacement set can add this optional atlas of eight cutouts. Missing or invalid artwork uses the built-in shapes.
pub(crate) fn upload_detail(
    renderer: &mut dyn blackbox_gfx::RenderBackend,
    active: Option<&crate::modding::content::replace::Active>,
) {
    let Some(field) = detail_field() else { return };
    let atlas = active
        .and_then(|set| set.textures().iter().find(|picture| picture.texture.name == "ROAD_LEAF_ATLAS"))
        .and_then(|picture| picture.whole().ok())
        .filter(|t| t.width == field.size && t.height == field.size)
        .and_then(|texture| blackbox_tpk::decode_rgba8(&texture));
    renderer.set_surface_detail_with_leaves(field, atlas.as_deref());
}

/// A grey-and-alpha PNG: grey the height, alpha the roughness, both about 128.
fn decode(bytes: &[u8]) -> anyhow::Result<SurfaceDetail> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info()?;
    let mut pixels = vec![0; reader.output_buffer_size().unwrap_or(0)];
    let frame = reader.next_frame(&mut pixels)?;
    anyhow::ensure!(
        frame.color_type == png::ColorType::GrayscaleAlpha && frame.bit_depth == png::BitDepth::Eight,
        "the detail field must be 8-bit grey and alpha"
    );
    anyhow::ensure!(frame.width == frame.height, "the detail field must be square");
    let texels = &pixels[..frame.buffer_size()];
    Ok(SurfaceDetail {
        size: frame.width,
        height: texels.iter().step_by(2).copied().collect(),
        roughness: texels.iter().skip(1).step_by(2).copied().collect(),
        slope_per_step: SLOPE_PER_STEP,
        roughness_per_step: ROUGHNESS_PER_STEP,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(hash: u32) -> RoadSurface {
        for_diffuse(hash).0
    }

    #[test]
    fn line_strips_are_markings_and_lane_strips_asphalt() {
        assert_eq!(class(0xdbd32c25), RoadSurface::Marking, "TRNS_ALL_LB_PAVEMENTA_W");
        assert_eq!(class(0x4921de2e), RoadSurface::Marking, "TRNS_ALL_LA_PAVEMENTA_Y");
        assert_eq!(class(0x914a8455), RoadSurface::Marking, "TRNS_ALL_LZ_PAVEMENTA_Y hazard stripes");
        assert_eq!(class(0x97fbd9bb), RoadSurface::Marking, "TRNS_ALL_LZ_PAVEMENTA_P crosswalk");
        assert_eq!(class(0xdb34b2a4), RoadSurface::Asphalt, "TRNS_ALL_LB_PAVEMENTA_N");
        assert_eq!(class(0xaa52ce6b), RoadSurface::Asphalt, "TRNS_ALL_LW_PAVEMENTB_I");
        assert_eq!(class(0x916c5ac1), RoadSurface::Other, "a sidewalk");
        assert_eq!(class(0xc48ab616), RoadSurface::Other, "a grass-to-pavement transition");
        assert_eq!(for_diffuse(0xdbd32c25).1, RoadTraits::default(), "Rockport's roads take the options as they are");
        assert_eq!(class(0x7c91_e521), RoadSurface::Marking, "TRN_PAVA_YL_01_D of Palmont");
        assert_eq!(for_diffuse(0x7c91_e521).1.look, roads::PALMONT);
        assert!(ASPHALT.iter().all(|hash| !MARKING.contains(hash)));
    }

    #[test]
    fn the_bundled_field_decodes_and_is_centred() {
        let field = detail_field().expect("bundled field");
        assert_eq!(field.size, 512);
        assert_eq!(field.height.len(), 512 * 512);
        assert_eq!(field.roughness.len(), 512 * 512);
        let mean = |v: &[u8]| v.iter().map(|&b| f64::from(b)).sum::<f64>() / v.len() as f64;
        assert!((mean(&field.height) - 128.0).abs() < 1.0, "high-passed height");
        assert!((mean(&field.roughness) - 128.0).abs() < 1.0, "high-passed roughness");
    }
}

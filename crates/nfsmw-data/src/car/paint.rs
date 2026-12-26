//! Body paint (docs/specs/car-assembly.md §7): the paint part's colour, and the flat
//! texture that stands in for the composite skin of skinnable cars.

use blackbox_carparts::Part;
use blackbox_hash::bstring_hash;
use blackbox_tpk::{AlphaUsage, PixelFormat, Texture};

use super::LightMaterial;
use super::tables::CarTables;

/// Side of the generated paint texture (the game composites a 512×512 skin; a flat colour
/// needs no more than a few texels).
const PAINT_TEXTURE_SIZE: u32 = 4;

/// Name hash of `CARSKIN`, the light material the body groups name; drawing swaps it for the
/// paint's own material (`Paint::light_material`).
pub const CARSKIN: u32 = bstring_hash("CARSKIN");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paint {
    /// Part name, e.g. `METAL_L1_COLOR02`.
    pub name: String,
    pub rgb: [u8; 3],
    pub gloss: u8,
    /// Hash of the light material that replaces `CARSKIN` (e.g. `METPAINTSILVER`).
    pub light_material: Option<u32>,
}

/// What a swatch shows of a paint: its colour seen from the front and along the car's edges, the colour of its shine, and
/// how much of the world it mirrors (0 to 255).
/// Paints of one body colour differ in their light material, and only these tell them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shades {
    pub facing: [u8; 3],
    pub edge: [u8; 3],
    pub shine: [u8; 3],
    pub mirror: u8,
}

impl Shades {
    /// The shades of the body colour `rgb` under `material`.
    pub fn of(rgb: [u8; 3], material: &LightMaterial) -> Self {
        let lit = |scale: f32, colour: [f32; 3]| {
            std::array::from_fn(|i| (f32::from(rgb[i]) * scale * colour[i]).clamp(0.0, 255.0) as u8)
        };
        let shine = |scale: f32, colour: [f32; 3]| colour.map(|c| (255.0 * scale * c).clamp(0.0, 255.0) as u8);
        Self {
            facing: lit(material.diffuse_max_scale, material.diffuse_max),
            edge: lit(material.diffuse_min_scale, material.diffuse_min),
            shine: shine(material.specular_max_scale, material.specular_max),
            mirror: shine(material.envmap_max_scale, material.envmap_max).into_iter().max().unwrap_or(0),
        }
    }
}

impl Paint {
    /// The paint's shades, when the light material it names is installed.
    pub fn shades(&self, t: &CarTables) -> Option<Shades> {
        let material = t.light_materials.iter().find(|material| Some(material.name_hash) == self.light_material)?;
        Some(Shades::of(self.rgb, material))
    }

    pub fn of(t: &CarTables, part: &Part) -> Self {
        let channel = |name| t.parts.attribute(part, name).map_or(0, |v| v.min(255) as u8);
        Self {
            name: t.parts.name(part).to_owned(),
            rgb: [channel("RED"), channel("GREEN"), channel("BLUE")],
            gloss: channel("GLOSS"),
            light_material: t.parts.attribute(part, "LIGHT_MATERIAL_NAME"),
        }
    }

    /// A flat texture of this colour named `name` (the game fills every texel with the paint;
    /// stock cars have no vinyl on top).
    pub fn texture(&self, name: &str) -> Texture {
        let [r, g, b] = self.rgb;
        let texels = (PAINT_TEXTURE_SIZE * PAINT_TEXTURE_SIZE) as usize;
        Texture {
            name: name.to_owned(),
            name_hash: bstring_hash(name),
            width: PAINT_TEXTURE_SIZE,
            height: PAINT_TEXTURE_SIZE,
            mip_levels: 1,
            format: PixelFormat::Argb8888,
            compression_type: 0,
            alpha_usage: AlphaUsage::None,
            alpha_sorting: false,
            alpha_blend: 0,
            flags: 0,
            tilable_uv: 0,
            // A8R8G8B8 is stored B, G, R, A. The game keeps the gloss in alpha for the car
            // shader; drawn opaque here.
            data: [b, g, r, 0xFF].repeat(texels),
            palette: Vec::new(),
        }
    }

    pub fn hex(&self) -> String {
        let [r, g, b] = self.rgb;
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

/// Body and paintable accessory placeholders share the selected body colour.
pub fn skin_placeholders(base_model_name: &str) -> [String; 4] {
    [format!("{base_model_name}_SKIN1"), "GLOBAL_SKIN1".to_owned(), "SPOILER_SKIN1".to_owned(), "ROOF_SKIN".to_owned()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carskin_is_the_hash_cars_name() {
        // Seen in the solids of every car file as an unlisted light material (docs/specs/car-assembly.md §7).
        assert_eq!(CARSKIN, 0xD6D6_080A);
    }
}

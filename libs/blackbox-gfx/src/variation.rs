//! How a tiled scenery texture may be varied so that its repeats stop showing (`RenderBackend::set_texture_variation`).

/// Large, soft changes of brightness and warmth that are anchored in the world, so no two repeats look the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VariationTone {
    #[default]
    None,
    /// Concrete, sidewalks, brick and metal: mild staining.
    Built,
    /// Grass, earth and rock: stronger patches.
    Ground,
}

/// The direction in which a picture may be read at another offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VariationAxis {
    /// Along the longer side of the picture (both, when it is square): a strip has an authored edge across it.
    #[default]
    Longer,
    Both,
    /// Along u only: brick, stone and stained concrete, whose courses and drip lines must stay level.
    U,
    /// Along v only: the same for a picture that lies on its side.
    V,
}

/// How a scenery texture takes rain (`RenderExperiments::enhanced_wet_surfaces`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RainFinish {
    /// Concrete, brick, rock, soil and bark: they soak it up and go darker.
    #[default]
    Porous,
    /// Metal, paint, tiles and signs: a film that shines.
    Hard,
    /// Grass and leaves: slightly darker, hardly a shine.
    Plant,
    /// Water, lights and backdrops.
    Never,
}

/// The optical finish of the front of a retroreflective panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sheeting {
    #[default]
    None,
    Weathered,
    Standard,
}

/// What texture variation may do to one texture. The default leaves it as authored.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TextureVariation {
    /// The size over which the picture is read at another offset: in texture repeats, but in metres for the axes `U` and
    /// `V`. 0 never moves it. Below 8.
    pub cell: f32,
    pub axis: VariationAxis,
    /// The equal panels the picture holds along `U` or `V`: offsets are whole panels, so joints meet. 0 offsets freely.
    /// At most 15.
    pub steps: u8,
    /// Keep the picture in place and move only its large stains (`U` or `V`): for a picture of one panel.
    pub stains: bool,
    pub tone: VariationTone,
    /// The variation map this texture uses (`SurfaceLayers::maps`), counted from 1. 0: none.
    pub map: u8,
    /// Decals lie on surfaces drawn with this texture.
    pub decals: bool,
    pub rain: RainFinish,
    pub sheeting: Sheeting,
}

impl TextureVariation {
    /// The second value the texture and material data carry: minus (the decals flag, plus 2 times the map, plus the rain
    /// finish in eighths and the sheeting in sixty-fourths). Both rounded fields keep their old values.
    pub fn layer_code(self) -> f32 {
        let finish = match self.rain {
            RainFinish::Porous => 0,
            RainFinish::Hard => 1,
            RainFinish::Plant => 2,
            RainFinish::Never => 3,
        };
        let layers = u16::from(self.decals) + 2 * u16::from(self.map);
        -(f32::from(layers) + f32::from(finish as u8) / 8.0 + f32::from(self.sheeting as u8) / 64.0)
    }

    /// The value the backend's texture and material data carry: the cell, plus 8 times the axis, the tone (*4), the stains
    /// flag (*16) and the steps (*32). 0 is off.
    pub fn code(self) -> f32 {
        let cell = if self.cell.is_finite() { self.cell.clamp(0.0, 7.75) } else { 0.0 };
        let axis = match self.axis {
            VariationAxis::Longer => 0,
            VariationAxis::Both => 1,
            VariationAxis::U => 2,
            VariationAxis::V => 3,
        };
        let tone = match self.tone {
            VariationTone::None => 0,
            VariationTone::Built => 1,
            VariationTone::Ground => 2,
        };
        let bits = axis + 4 * tone + 16 * u16::from(self.stains) + 32 * u16::from(self.steps.min(15));
        cell + 8.0 * f32::from(bits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rain_finish_travels_beside_the_decals_and_the_map() {
        let sign = TextureVariation { rain: RainFinish::Hard, ..Default::default() };
        assert_eq!((sign.code(), sign.layer_code()), (0.0, -0.125));
        let hedge = TextureVariation { map: 100, decals: true, rain: RainFinish::Never, ..Default::default() };
        assert_eq!(hedge.layer_code(), -201.375);
        for sheeting in [Sheeting::None, Sheeting::Weathered, Sheeting::Standard] {
            let code = -TextureVariation { sheeting, map: 255, ..hedge }.layer_code();
            assert_eq!(code.round(), 511.0);
            assert_eq!((code.fract() * 8.0).round(), 3.0);
            assert_eq!((code * 8.0).fract() * 8.0, f32::from(sheeting as u8));
        }
    }

    #[test]
    fn the_code_keeps_the_parts_apart_and_the_default_is_off() {
        assert_eq!(TextureVariation::default().code(), 0.0);
        let grass = TextureVariation {
            cell: 1.5,
            axis: VariationAxis::Both,
            tone: VariationTone::Ground,
            ..Default::default()
        };
        assert_eq!(grass.code(), 1.5 + 8.0 * (1.0 + 8.0));
        let wall = TextureVariation { tone: VariationTone::Built, ..Default::default() };
        assert_eq!(wall.code(), 32.0);
        let panels = TextureVariation {
            cell: 7.25,
            axis: VariationAxis::V,
            steps: 4,
            stains: true,
            tone: VariationTone::Built,
            ..Default::default()
        };
        assert_eq!(panels.code(), 7.25 + 8.0 * (3.0 + 4.0 + 16.0 + 128.0));
        let wild = TextureVariation { cell: 100.0, ..Default::default() };
        assert_eq!(wild.code(), 7.75, "a wild cell never spills into the flags");
        assert_eq!(TextureVariation { cell: f32::NAN, ..Default::default() }.code(), 0.0);
        assert_eq!(TextureVariation { steps: 255, ..Default::default() }.code(), 8.0 * 480.0);
    }
}

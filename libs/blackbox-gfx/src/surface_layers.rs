//! What varies and dresses the surfaces of a static world (`RenderBackend::set_surface_layers`): variation maps, which
//! recolour the bricks, blocks and blotches of a repeating picture in place, and decals projected on what lies there.
//! `docs/specs/surface-layers.md`.

/// The side of a variation map, in texels.
pub const VARIATION_MAP_SIZE: u32 = 512;
/// The side of a decal picture, in texels.
pub const LAYER_PICTURE_SIZE: u32 = 1024;
/// Most variation maps.
pub const MAX_VARIATION_MAPS: usize = 64;
/// Colour pictures. Each may have a companion in the same 256-layer BC3 array.
pub const MAX_PICTURES: usize = 128;

/// The variation maps, decal pictures and decals of a world.
#[derive(Debug, Clone, Default)]
pub struct SurfaceLayers {
    /// RGBA8 pictures of [`VARIATION_MAP_SIZE`], each with its full mip chain (largest first, no padding). RGB is the gain
    /// `2^((v / 255 - 0.5) * 4)` in linear light that evens the picture out there; A is the number of the brick or block
    /// the texel belongs to (0: none).
    pub maps: Vec<Vec<u8>>,
    /// BC3 pictures of [`LAYER_PICTURE_SIZE`], each with its full mip chain. Optional relief pictures
    /// follow the colours. A decal refers to both by absolute array layer.
    pub pictures: Vec<Vec<u8>>,
    pub decals: Vec<SurfaceDecal>,
}

/// A picture projected on the surfaces close to its plane that face the same way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceDecal {
    /// Index in [`SurfaceLayers::pictures`].
    pub picture: u8,
    /// Optional BC3 companion with right/down normal components, specular level and height.
    pub relief: Option<u8>,
    /// The picture multiplies the surface (a stain) instead of covering it (paint).
    pub stain: bool,
    pub centre: [f32; 3],
    /// Unit vectors: out of the surface, to the picture's right and to its top.
    pub normal: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    /// Width and height, in world units.
    pub size: [f32; 2],
    pub opacity: f32,
    pub tint: [f32; 3],
}

impl crate::RenderExperiments {
    /// The switches of the surface layers as one number for the shaders: 1 for in-place variation, 2 for decals, and
    /// a quarter of the wear as the fraction.
    pub fn surface_layer_switches(&self) -> f32 {
        let wear = if self.surface_wear.is_finite() { self.surface_wear.clamp(0.0, 3.0) } else { 0.0 };
        f32::from(u8::from(self.surface_variation) + 2 * u8::from(self.surface_decals)) + 0.25 * wear
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_switches_keep_the_wear_apart_from_the_flags() {
        let mut options = crate::RenderExperiments { surface_wear: 2.0, ..Default::default() };
        (options.surface_variation, options.surface_decals) = (false, true);
        assert_eq!(options.surface_layer_switches(), 2.5);
        options.surface_variation = true;
        options.surface_wear = 90.0;
        assert_eq!(options.surface_layer_switches(), 3.75);
        options.surface_wear = f32::NAN;
        assert_eq!(options.surface_layer_switches(), 3.0);
    }
}

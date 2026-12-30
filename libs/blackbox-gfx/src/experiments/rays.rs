/// Parts of the hardware reflections, to compare them while the game runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RayParts {
    /// Ray Reconstruction learns how far away a reflected object is, and how smooth the wet road in front of it.
    pub distance: bool,
    /// Other cars in a reflection have windows and lit lamps, and bent panels mirror without shimmer.
    pub cars: bool,
    /// Glowing artwork on signs, which the scene draws blended, is in the reflections.
    pub signs: bool,
}

impl Default for RayParts {
    fn default() -> Self {
        Self { distance: true, cars: true, signs: true }
    }
}

impl RayParts {
    /// None of the parts: the reflections as they were before.
    pub const NONE: Self = Self { distance: false, cars: false, signs: false };

    /// The switches as the shaders read them (`ray_reflection.wgsl`).
    pub fn bits(self) -> u32 {
        u32::from(self.distance) | u32::from(self.cars) << 1 | u32::from(self.signs) << 3
    }
}

/// Parts of the hardware reflections, to compare them while the game runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RayParts {
    /// Ray Reconstruction learns how far away a reflected object is, and how smooth the wet road in front of it.
    pub distance: bool,
    /// Other cars in a reflection have windows and lit lamps, and bent panels mirror without shimmer.
    pub cars: bool,
    /// Glowing artwork on signs, which the scene draws blended, is in the reflections.
    pub signs: bool,
    /// With Ray Reconstruction every wet road mirrors what stands around it, not just the pools.
    pub road: bool,
}

impl Default for RayParts {
    fn default() -> Self {
        Self { distance: true, cars: true, signs: true, road: true }
    }
}

impl RayParts {
    /// None of the parts: the reflections as they were before.
    pub const NONE: Self = Self { distance: false, cars: false, signs: false, road: false };

    /// The switches as the shaders read them (`ray_reflection.wgsl`). Path tracing has bits 0 to 3 and 8 to 11.
    pub fn bits(self) -> u32 {
        u32::from(self.cars) << 4
            | u32::from(self.road) << 5
            | u32::from(self.signs) << 6
            | u32::from(self.distance) << 7
    }
}

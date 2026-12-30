/// Parts of the hardware reflections, to compare them while the game runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RayParts {
    /// Ray Reconstruction learns how far away a reflected object is, and how smooth the wet road in front of it.
    pub distance: bool,
}

impl Default for RayParts {
    fn default() -> Self {
        Self { distance: true }
    }
}

impl RayParts {
    /// None of the parts: the reflections as they were before.
    pub const NONE: Self = Self { distance: false };
}

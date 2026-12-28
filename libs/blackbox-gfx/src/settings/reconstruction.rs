//! DLSS Ray Reconstruction: one model that upscales and removes the noise of traced light.

/// A request for Ray Reconstruction in place of DLSS Super Resolution. It runs with DLSS as the upscaler on a
/// supported adapter while RT sun shadows are on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RayReconstruction {
    /// Leave the noise of the traced shadows in the image for the model, in place of the mask filters.
    pub enabled: bool,
    /// The model: 0 uses the NVIDIA default, 4-6 select D/E/F.
    pub preset: u32,
    /// Sun rays per pixel.
    pub rays: u32,
}

impl Default for RayReconstruction {
    fn default() -> Self {
        Self { enabled: false, preset: 0, rays: 2 }
    }
}

impl RayReconstruction {
    pub fn sanitized(self) -> Self {
        Self {
            preset: match self.preset {
                4..=6 => self.preset,
                _ => 0,
            },
            rays: self.rays.clamp(1, 8),
            ..self
        }
    }
}

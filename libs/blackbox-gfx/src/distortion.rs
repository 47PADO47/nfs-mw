//! Sparse screen-space displacement, composed before UI and excluded from scene captures.
use crate::TextureHandle;

/// A drop of clear water: it shows the scene around it small and upside down, whatever the displacement texture holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterDrop {
    /// 0 to 1: makes its outline differ from others.
    pub shape: f32,
    /// How much longer than wide it is, from 1, and which way it points: radians from down towards the left.
    pub stretch: f32,
    pub angle: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistortionRegion {
    /// Top-left and size in normalized screen coordinates, Y down.
    pub rect: [f32; 4],
    /// Source UV origin and signed extent. Negative extents flip the source axis.
    pub uv_rect: [f32; 4],
    /// Scene UV = sampled displacement GB * zw + xy. For a water drop its centre and half its size.
    pub sample_transform: [f32; 4],
    pub opacity: f32,
    pub brightness: f32,
    /// A drop of water in place of the displacement texture. `uv_rect` then runs from -1 to 1.
    pub water: Option<WaterDrop>,
}

#[derive(Debug, Clone)]
pub struct ScreenDistortion {
    pub texture: TextureHandle,
    pub regions: Vec<DistortionRegion>,
}

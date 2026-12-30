//! A bounded spotlight supplied by a game, independent of the renderer backend.
/// A short, unshadowed line emitter. The axis and the normal facing away from the
/// lit surface are unit vectors. Range is measured from the nearest point of the line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightStrip {
    pub center: [f32; 3],
    pub axis: [f32; 3],
    pub up: [f32; 3],
    pub half_length: f32,
    /// A frosted cover spreads the light instead of projecting a bright tube image.
    pub diffused: bool,
    pub range: f32,
    pub color: [f32; 3],
}

impl LightStrip {
    pub fn valid(&self) -> bool {
        let unit = |v: [f32; 3]| (v.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 0.001;
        self.center.iter().all(|v| v.is_finite())
            && unit(self.axis)
            && unit(self.up)
            && (0.01..=10.0).contains(&self.half_length)
            && (0.1..=20.0).contains(&self.range)
            && self.color.iter().all(|v| v.is_finite() && *v >= 0.0)
    }
}

/// Angular modulation for a bounded spotlight with an upper cutoff.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamCutoff {
    pub normal: [f32; 3],
    pub asymmetric_projector: bool,
    /// Concentrate additional diffuse light near the optical axis beyond the foreground.
    pub long_throw: bool,
}
impl From<[f32; 3]> for BeamCutoff {
    fn from(normal: [f32; 3]) -> Self {
        Self { normal, asymmetric_projector: false, long_throw: false }
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LocalLight {
    pub position: [f32; 3],
    pub range: f32,
    /// Unit direction from the fixture into the scene.
    pub direction: [f32; 3],
    pub outer_cos: f32,
    /// Artistic diffuse illumination in the renderer's authored colour domain.
    pub color: [f32; 3],
    pub inner_cos: f32,
    /// Optional world-space cutoff plane. Fade where the outgoing unit ray dotted with this vector rises
    /// from 0.10 to 0.30. A longer normal gives a sharper edge.
    pub upper_plane: Option<BeamCutoff>,
    /// Whether this light spends a local shadow-map slot.
    pub casts_shadow: bool,
    /// Scene object that must not block its own light.
    pub shadow_exclude: Option<crate::InstanceKey>,
}
impl LocalLight {
    pub fn valid(&self) -> bool {
        let upper_valid = self.upper_plane.is_none_or(|v| {
            v.normal.iter().all(|x| x.is_finite()) && v.normal.iter().map(|x| x * x).sum::<f32>() > 0.001
        });
        upper_valid
            && self.position.iter().chain(&self.direction).chain(&self.color).all(|v| v.is_finite())
            && self.range.is_finite()
            && self.range > 0.3
            && self.range <= 1000.0
            && self.direction.iter().map(|v| v * v).sum::<f32>() > 0.001
            && self.color.iter().all(|v| *v >= 0.0)
            && (0.05..0.999).contains(&self.outer_cos)
            && self.inner_cos.is_finite()
            && self.inner_cos > self.outer_cos
            && self.inner_cos <= 1.0
    }
}

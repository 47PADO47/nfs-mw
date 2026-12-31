//! Bounded lights supplied by a game, independent of the renderer backend.
/// The light from tubes hidden under a car: one soft shape on the ground, bounded by the body's outline and the tyres.
/// The axis (forward) and the normal facing away from the ground are unit vectors; lengths are metres in that frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnderbodyLight {
    /// Middle of the outline, at the height of the body's lowest edge.
    pub center: [f32; 3],
    pub axis: [f32; 3],
    pub up: [f32; 3],
    /// Half the outline's length and width.
    pub half: [f32; 2],
    /// Height of `center` over level ground with the car standing on it.
    pub clearance: f32,
    /// Front and rear wheels: place along the axis, and how far out the tyre's outer face stands.
    pub wheels: [[f32; 2]; 2],
    pub wheel_radius: f32,
    /// Brightness of the sides, the front and the rear.
    pub gains: [f32; 3],
    /// Light only the part of the car around this place along the axis.
    pub sweep: Option<f32>,
    /// Light that runs around the car: the angle of its head from the front, over the left side.
    pub chase: Option<f32>,
    /// Color along the sides.
    pub color: [f32; 3],
    /// Color at the front and the rear.
    pub ends: [f32; 3],
}

impl UnderbodyLight {
    /// Nothing beyond this distance from the centre is lit.
    pub fn reach(&self) -> f32 {
        self.half[0].hypot(self.half[1]) + 1.6
    }

    pub fn valid(&self) -> bool {
        let unit = |v: [f32; 3]| (v.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 0.001;
        let positive = |v: &[f32]| v.iter().all(|v| v.is_finite() && *v >= 0.0);
        self.center.iter().chain(self.wheels.as_flattened()).all(|v| v.is_finite())
            && unit(self.axis)
            && unit(self.up)
            && self.half.iter().all(|v| (0.2..=10.0).contains(v))
            && (0.01..=2.0).contains(&self.clearance)
            && (0.05..=2.0).contains(&self.wheel_radius)
            && self.sweep.is_none_or(|x| x.abs() < 100.0)
            && self.chase.is_none_or(|x| (0.0..=std::f32::consts::TAU).contains(&x))
            && positive(&self.gains)
            && positive(&self.ends)
            && positive(&self.color)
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
/// Runs of a list of lights that a renderer treats differently, as ranges of its indices.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LightRuns {
    /// Rear lamps. Their direction points along the car's rear axis.
    pub tails: std::ops::Range<usize>,
    /// Lights that shine on surfaces only: no beam in fog or falling rain.
    pub surface_only: std::ops::Range<usize>,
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

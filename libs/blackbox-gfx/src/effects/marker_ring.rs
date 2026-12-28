//! A glowing, ground-standing marker cylinder: an emissive shell with a ground contact glow.

use glam::Vec3;

/// An emissive cylindrical shell standing on the ground, as used for activity and checkpoint markers.
///
/// The shell lies between `inner_radius` and `radius` around the vertical axis through `base`, from `base.z`
/// to `base.z + height`. It is drawn additively against the finished scene depth, so it fades where it meets
/// the ground or other geometry, and it lays a thin glow on the ground under the outer wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkerRing {
    /// Centre of the ring on the ground.
    pub base: Vec3,
    /// Outer radius of the shell, in world units.
    pub radius: f32,
    /// Inner radius of the shell, at most `radius`.
    pub inner_radius: f32,
    /// Height of the shell above `base`.
    pub height: f32,
    /// Linear emission colour.
    pub color: [f32; 3],
    /// Emission multiplier; zero hides the ring.
    pub intensity: f32,
    /// Animation time in seconds, for the drifting energy pattern.
    pub time: f32,
    /// Coverage from 0 to 1, for fading in and out with distance.
    pub fade: f32,
}

impl MarkerRing {
    /// Whether every value is finite and the ring has a visible extent and emission.
    pub fn is_drawable(&self) -> bool {
        let values = [self.radius, self.inner_radius, self.height, self.intensity, self.time, self.fade];
        self.base.is_finite()
            && values.iter().chain(&self.color).all(|v| v.is_finite())
            && self.radius > 0.0
            && self.height > 0.0
            && self.intensity > 0.0
            && self.fade > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring() -> MarkerRing {
        MarkerRing {
            base: Vec3::ZERO,
            radius: 6.0,
            inner_radius: 5.0,
            height: 1.8,
            color: [1.0, 0.8, 0.0],
            intensity: 1.0,
            time: 0.0,
            fade: 1.0,
        }
    }

    #[test]
    fn a_ring_needs_extent_emission_and_finite_values() {
        assert!(ring().is_drawable());
        assert!(!MarkerRing { radius: 0.0, ..ring() }.is_drawable());
        assert!(!MarkerRing { fade: 0.0, ..ring() }.is_drawable());
        assert!(!MarkerRing { intensity: 0.0, ..ring() }.is_drawable());
        assert!(!MarkerRing { color: [f32::NAN, 0.0, 0.0], ..ring() }.is_drawable());
    }
}

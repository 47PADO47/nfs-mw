//! Connected camera-facing ribbon with one head-to-tail coordinate across all segments.
use super::{EffectLayer, EffectVertex};
use glam::Vec3;

impl EffectLayer {
    /// Points run head to tail. Shared edge positions prevent gaps at turns.
    pub fn ribbon(
        out: &mut Vec<EffectVertex>,
        points: &[Vec3],
        width: f32,
        color: [u8; 4],
        camera: Vec3,
        forward: Vec3,
    ) {
        if width <= 0.0 || !width.is_finite() {
            return;
        }
        Self::ribbon_with_profile(out, points, color, camera, forward, |distance, _, _| {
            let root = (distance / 0.35).clamp(0.0, 1.0);
            width * (0.12 + 0.88 * root * root * (3.0 - 2.0 * root))
        });
    }

    /// The half-width at each shared edge can depend on distance from the head, fraction
    /// along the path and the transverse unit vector in world space.
    pub fn ribbon_with_profile(
        out: &mut Vec<EffectVertex>,
        points: &[Vec3],
        color: [u8; 4],
        camera: Vec3,
        forward: Vec3,
        radius: impl Fn(f32, f32, Vec3) -> f32,
    ) {
        if points.len() < 2 || points.iter().any(|p| !p.is_finite()) {
            return;
        }
        let total: f32 = points.windows(2).map(|p| p[0].distance(p[1])).sum();
        if total < 1e-5 {
            return;
        }
        let mut along = 0.0;
        let mut previous = None;
        for (i, &point) in points.iter().enumerate() {
            if i > 0 {
                along += point.distance(points[i - 1]) / total;
            }
            let before = points[i.saturating_sub(1)];
            let after = points[(i + 1).min(points.len() - 1)];
            let tangent = (before - after).normalize_or(-forward);
            let view = (camera - point).normalize_or(-forward);
            let direction = tangent.cross(view).normalize_or(Vec3::Z);
            let side = direction * radius(along * total, along.min(1.0), direction).max(0.0);
            if let Some((last, last_side, start)) = previous {
                // A single diagonal across a taper bends the interpolated mask off centre.
                // Keep the peak on the path itself, even where the width changes rapidly.
                Self::particle_quad_uv(
                    out,
                    [last - last_side, last, point, point - side],
                    color,
                    [0.0; 2],
                    [[0.0, start], [0.5, along.min(1.0)]],
                );
                Self::particle_quad_uv(
                    out,
                    [last, last + last_side, point + side, point],
                    color,
                    [0.0; 2],
                    [[0.5, start], [1.0, along.min(1.0)]],
                );
            }
            previous = Some((point, side, along));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ribbon_profile_projects_shared_edges_with_one_continuous_fade() {
        let path = [Vec3::ZERO, Vec3::X, Vec3::X * 4.0];
        let mut vertices = Vec::new();
        EffectLayer::ribbon_with_profile(
            &mut vertices,
            &path,
            [255; 4],
            Vec3::Z,
            -Vec3::Z,
            |distance, fraction, side| {
                assert!((side.length() - 1.0).abs() < 1e-5);
                assert!((fraction - distance / 4.0).abs() < 1e-5);
                0.25 - 0.05 * distance
            },
        );
        assert_eq!(vertices.len(), 24);
        assert_eq!(vertices[0].uv, [0.0, 0.0]);
        assert_eq!(vertices[2].uv, [0.5, 0.25]);
        assert_eq!(vertices[2].position, path[1].to_array());
        assert_eq!(vertices[20].uv, [1.0, 1.0]);
        assert_eq!(vertices[2].position, vertices[13].position);
        assert_eq!(vertices[5].position, vertices[12].position);
        for (index, radius) in [(0, 0.25), (8, 0.20), (20, 0.05)] {
            assert!((vertices[index].position[1].abs() - radius).abs() < 1e-5);
        }
    }
}

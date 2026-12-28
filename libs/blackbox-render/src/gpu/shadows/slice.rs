//! The part of a near cascade's map that the view reads.
//!
//! A cascade covers a sphere around its slice of the view frustum, so its texels stay put while the camera turns, but
//! the view only reads the slice itself. Alpha-tested casters (foliage) are nearly all of what a near map costs, and
//! those whose shadow falls beside the slice are left out of it. Reflection captures and ray hits do read a map beside
//! the slice: there they take the third cascade as well, which leaves nothing out (`capture_sun_visibility`).
use super::fit::Params;
use blackbox_gfx::{FrameParams, Projection, RenderExperiments};
use glam::{Mat4, Vec2, Vec3};

/// The cascades that leave casters out: the nearest two.
pub(super) const CULLED: usize = 2;
/// The start of a cascade's slice as a share of the end of the one before it: the wider of the two overlaps.
const OVERLAP: f32 = 0.65;
/// Texels kept around the slice: the blocker search and the filter, plus what a map that waits a frame may trail by.
const MARGIN: f32 = 96.0;

/// Whether the near cascades of these settings leave casters out. The cached path keeps whole static maps, and a map
/// that is shown as a diagnostic stays whole.
pub(super) fn culls(settings: &RenderExperiments, cascades: usize) -> bool {
    cascades > CULLED
        && !settings.cached_shadows
        && settings.shadow_projection.is_none()
        && settings.lighting_debug == blackbox_gfx::LightingDebug::Off
}

/// Tangents of the view's half angles, across and up.
fn tangents(frame: &FrameParams) -> Option<Vec2> {
    let Projection::PerspectiveInfiniteReverse { fov_y, aspect, .. } = frame.projection else { return None };
    let up = (fov_y * 0.5).tan();
    Some(Vec2::new(up * aspect, up))
}

/// The cosine of the widest cone that fits inside the view: a receiver outside it may be outside the slice.
pub(super) fn inner_cone(frame: &FrameParams) -> f32 {
    let Some(tangents) = tangents(frame) else { return 1.0 };
    1.0 / (1.0 + tangents.min_element().powi(2)).sqrt()
}

/// A slice's outline seen from the light.
pub(super) struct Slice {
    matrix: Mat4,
    /// Clip units per metre across the map.
    scale: f32,
    /// Each edge's outward normal and its offset, margin included.
    edges: Vec<(Vec2, f32)>,
}

impl Slice {
    /// The outline of `cascade`'s slice in the map drawn with `matrix`. `None` for a cascade that keeps every caster.
    pub fn new(frame: &FrameParams, matrix: Mat4, params: &Params, cascade: usize) -> Option<Self> {
        if cascade >= CULLED {
            return None;
        }
        let across = tangents(frame)?;
        let start = match cascade {
            0 => 0.0,
            _ => params.splits[cascade - 1] * OVERLAP,
        };
        let inverse = frame.view.inverse();
        let mut points = Vec::with_capacity(8);
        for depth in [start, params.splits[cascade]] {
            for corner in [Vec2::NEG_ONE, Vec2::new(1.0, -1.0), Vec2::ONE, Vec2::new(-1.0, 1.0)] {
                let point = (corner * across).extend(-1.0) * depth;
                points.push(matrix.project_point3(inverse.transform_point3(point)).truncate());
            }
        }
        let scale = matrix.transpose().x_axis.truncate().length();
        let margin = params.texels[cascade] * MARGIN * scale;
        let outline = hull(points);
        let edges = outline.iter().zip(outline.iter().cycle().skip(1)).filter_map(|(a, b)| {
            let along = (b - a).try_normalize()?;
            let normal = Vec2::new(along.y, -along.x);
            Some((normal, normal.dot(*a) + margin))
        });
        Some(Self { matrix, scale, edges: edges.collect() })
    }

    /// Whether the shadow of a sphere may fall on the slice.
    pub fn reaches(&self, center: Vec3, radius: f32) -> bool {
        let point = self.matrix.project_point3(center).truncate();
        self.edges.iter().all(|(normal, offset)| normal.dot(point) <= offset + radius * self.scale)
    }
}

/// The convex outline of `points`, counter-clockwise (Andrew's monotone chain).
fn hull(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let mut outline = chain(points.iter());
    let upper = chain(points.iter().rev());
    outline.pop();
    outline.extend(upper);
    outline.pop();
    outline
}

fn chain<'a>(points: impl Iterator<Item = &'a Vec2>) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = Vec::new();
    for &point in points {
        while let [.., a, b] = out[..]
            && (b - a).perp_dot(point - b) <= 0.0
        {
            out.pop();
        }
        out.push(point);
    }
    out
}

#[cfg(test)]
#[path = "slice_tests.rs"]
mod tests;

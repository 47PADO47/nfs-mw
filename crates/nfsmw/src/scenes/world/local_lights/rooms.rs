//! The rooms behind the windows: `window.wgsl` picks the same ones, so the light on the sidewalk belongs to the window
//! it falls from.
use glam::{Mat4, Vec2, Vec3};

/// Where the texture of a pane has its origin, in the frame of its model. Panes that share it share a room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::scenes::world) struct Room {
    origin: Vec3,
}

impl Room {
    pub(super) fn behind(p: [Vec3; 3], uv: [Vec2; 3], _at: Vec3) -> Option<Self> {
        let (e1, e2) = (p[1] - p[0], p[2] - p[0]);
        let (d1, d2) = (uv[1] - uv[0], uv[2] - uv[0]);
        let det = d1.perp_dot(d2);
        if det.abs() < 1e-9 {
            return None;
        }
        let (du, dv) = ((e1 * d2.y - e2 * d1.y) / det, (e2 * d1.x - e1 * d2.x) / det);
        Some(Self { origin: p[0] - du * uv[0].x - dv * uv[0].y })
    }

    /// The colour of the lamps in the room of a model placed by `transform`; `None` when it is dark.
    pub(super) fn lamps(self, transform: Mat4) -> Option<Vec3> {
        let seed = hash((transform.transform_point3(self.origin) * 0.5 + 0.5).floor());
        (seed > 0.42).then(|| Vec3::new(1.0, 0.56, 0.27).lerp(Vec3::new(1.0, 0.83, 0.59), seed))
    }
}

/// `room_hash` of `window.wgsl`.
fn hash(cell: Vec3) -> f32 {
    let p = (cell * Vec3::new(0.1031, 0.1030, 0.0973)).fract_gl();
    let h = p + p.dot(Vec3::new(p.y, p.z, p.x) + 33.33);
    ((h.x + h.y) * h.z).fract()
}

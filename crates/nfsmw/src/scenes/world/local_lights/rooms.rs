//! The rooms behind the windows: `window_rooms.wgsl` picks the same ones, so the light on the sidewalk belongs to the window
//! it falls from.
use glam::{Mat4, Vec2, Vec2Swizzles, Vec3, Vec3Swizzles};

/// Where the texture of a pane has its origin, in the frame of its model, and which repeat of the texture it shows.
/// Panes that share both share a room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::scenes::world) struct Room {
    origin: Vec3,
    tile: Vec2,
}

impl Room {
    /// The room behind the pane `p` with texture coordinates `uv`, at the point `at` of its plane.
    pub(super) fn behind(p: [Vec3; 3], uv: [Vec2; 3], at: Vec3) -> Option<Self> {
        let (e1, e2) = (p[1] - p[0], p[2] - p[0]);
        let (d1, d2) = (uv[1] - uv[0], uv[2] - uv[0]);
        let det = d1.perp_dot(d2);
        if det.abs() < 1e-9 {
            return None;
        }
        let (du, dv) = ((e1 * d2.y - e2 * d1.y) / det, (e2 * d1.x - e1 * d2.x) / det);
        let origin = p[0] - du * uv[0].x - dv * uv[0].y;
        let (to, cross) = (at - origin, du.cross(dv));
        let area = cross.length_squared();
        if area < 1e-12 {
            return None;
        }
        let tile = Vec2::new(to.cross(dv).dot(cross), du.cross(to).dot(cross)) / area;
        Some(Self { origin, tile: tile.floor() })
    }

    /// The colour of the lamps in the room of a model placed by `transform`; `None` when it is dark.
    pub(super) fn lamps(self, transform: Mat4) -> Option<Vec3> {
        let cell = (transform.transform_point3(self.origin) * 0.5 + 0.5).floor();
        let seed = hash(cell + (self.tile * Vec2::new(17.0, 31.0)).extend(0.0));
        if seed <= 0.45 {
            return None;
        }
        let other = hash(cell.yzx() + (self.tile.yx() * Vec2::new(13.0, 7.0)).extend(0.0) + 5.0);
        let level = 0.40 + 2.40 * other.powi(3);
        Some(
            match seed {
                s if s > 0.95 => Vec3::new(0.50, 0.68, 1.0) * 0.6,
                s if s > 0.84 => Vec3::new(0.88, 0.96, 0.90),
                s => Vec3::new(1.0, 0.60, 0.29).lerp(Vec3::new(1.0, 0.80, 0.54), (s - 0.45) / 0.39),
            } * level,
        )
    }
}

/// `room_hash` of `window_rooms.wgsl`.
fn hash(cell: Vec3) -> f32 {
    let p = (cell * Vec3::new(0.1031, 0.1030, 0.0973)).fract_gl();
    let h = p + p.dot(Vec3::new(p.y, p.z, p.x) + 33.33);
    ((h.x + h.y) * h.z).fract()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wall along X whose texture repeats every 3 m, with the pane `i` metres along it.
    fn pane(i: f32) -> Room {
        let p = [Vec3::new(i, 5.0, 4.0), Vec3::new(i + 1.0, 5.0, 4.0), Vec3::new(i, 5.0, 5.0)];
        Room::behind(p, p.map(|p| Vec2::new(p.x / 3.0, -p.z / 3.0)), (p[0] + p[1] + p[2]) / 3.0).unwrap()
    }

    #[test]
    fn panes_in_one_repeat_of_the_texture_share_a_room() {
        assert_eq!(pane(0.2).tile, Vec2::new(0.0, -2.0));
        assert_eq!(pane(0.2).tile, pane(1.8).tile);
        assert_ne!(pane(0.2).tile, pane(3.2).tile);
        assert!(pane(0.2).origin.abs_diff_eq(Vec3::Y * 5.0, 1e-4));
    }

    #[test]
    fn about_half_of_the_rooms_are_lit_and_they_differ() {
        let rooms: Vec<_> = (0..1000).map(|i| pane(i as f32 * 3.0 + 0.2).lamps(Mat4::IDENTITY)).collect();
        let lit: Vec<_> = rooms.iter().flatten().map(|colour| colour.max_element()).collect();
        assert!((400..700).contains(&lit.len()), "{}", lit.len());
        let bright = lit.iter().filter(|level| **level > 1.6).count();
        assert!(bright > lit.len() / 20 && bright < lit.len() / 2, "{bright} of {}", lit.len());
    }
}

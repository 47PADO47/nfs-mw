//! The helicopter's frames and the chase's per-level lookups: how the physics frame becomes the render frame, the
//! player as the helicopter sees it, and the track's height sheet as its floor. Child of police, so it reads the
//! level tables of the parent directly.

use std::sync::Arc;

use blackbox_pursuit::helicopter::behaviour::Player;
use blackbox_pursuit::helicopter::control::{Floor, Heights};
use blackbox_roads::{HeightField, HeliSheet, HeliSurface};
use glam::{Mat3, Quat, Vec3};

use super::PlayerView;
use crate::scenes::world::space;

/// A physics-frame orientation as a render-frame one. The nose is the physics X axis, up is Y; render space has x
/// forward, y left and z up (`space`), so the render frame is rebuilt from the converted nose and up.
pub(super) fn render_rotation(orientation: Quat) -> Quat {
    let nose = space::to_render((orientation * Vec3::X).to_array());
    let up = space::to_render((orientation * Vec3::Y).to_array());
    let left = up.cross(nose);
    Quat::from_mat3(&Mat3::from_cols(nose, left, up))
}

/// `v` with its height removed.
pub(super) fn horizontal(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

/// The player as the helicopter sees it: one physical pose and full body velocity.
pub(super) fn to_body(player: &PlayerView) -> Player {
    let position = Vec3::from_array(space::to_physics(player.position));
    let forward = Vec3::from_array(space::to_physics(player.forward)).normalize_or_zero();
    let velocity = Vec3::from_array(space::to_physics(player.velocity));
    Player { position, velocity, forward }
}

/// The helicopter's floor: the track's height sheet and that of a joined city, the higher where both cover a point.
/// Physics `(x, z)` is the sheets' map point `(z, -x)` (`to_zone_space`); where neither covers it there is no floor.
#[derive(Default)]
pub struct HeliFloor {
    pub(super) sheet: Option<HeliSheet>,
    pub(super) joined: Option<Arc<HeightField>>,
}

impl HeliFloor {
    /// Without either sheet the helicopter keeps a flat floor.
    pub(super) fn is_known(&self) -> bool {
        self.sheet.is_some() || self.joined.is_some()
    }

    fn surface(&self, x: f32, z: f32) -> Option<HeliSurface> {
        let at = glam::Vec2::new(z, -x);
        let own = self.sheet.as_ref().and_then(|sheet| sheet.surface(at));
        let joined = self.joined.as_ref().and_then(|heights| heights.surface(at));
        own.into_iter().chain(joined).max_by(|a, b| a.height.total_cmp(&b.height))
    }
}

impl Heights for HeliFloor {
    fn elevation(&self, x: f32, z: f32) -> Option<f32> {
        match &self.joined {
            None => self.sheet.as_ref()?.elevation(glam::Vec2::new(z, -x)),
            Some(_) => self.surface(x, z).map(|s| s.height),
        }
    }

    fn floor(&self, x: f32, z: f32) -> Option<Floor> {
        let surface = self.surface(x, z)?;
        let n = surface.normal;
        Some(Floor { height: surface.height, normal: Vec3::new(-n.y, n.z, n.x) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blackbox_roads::HeliTriangle as Triangle;

    #[test]
    fn helicopter_prediction_keeps_sideways_and_vertical_target_velocity() {
        let velocity = Vec3::new(12.0, -8.0, 4.0);
        let view = PlayerView {
            nos_input: false,
            nitrous_boost: 0.0,
            position: Vec3::ZERO,
            velocity,
            forward: Vec3::X,
            speed: 12.0,
            nitrous: 0.0,
            throttle: 0.0,
        };
        assert_eq!(to_body(&view).velocity, Vec3::from_array(space::to_physics(velocity)));
        assert_ne!(to_body(&view).velocity, to_body(&view).forward * view.speed);
    }

    #[test]
    fn sheet_floor_rotates_the_same_triangle_normal_into_physics_space() {
        let sheet = HeliSheet::new(vec![Triangle {
            plane: [glam::Vec2::ZERO, glam::Vec2::new(10.0, 0.0), glam::Vec2::new(0.0, 10.0)],
            height: [0.0, 10.0, 0.0],
        }]);
        let sheet = HeliFloor { sheet: Some(sheet), joined: None };
        let floor = sheet.floor(-2.0, 2.0).unwrap();
        assert!((floor.height - 2.0).abs() < 1e-5);
        assert!((floor.normal - Vec3::new(0.0, 1.0, -1.0).normalize()).length() < 1e-5);
        assert!(sheet.floor(-20.0, 20.0).is_none());
    }

    #[test]
    fn a_joined_citys_floor_counts_where_the_tracks_sheet_ends_or_lies_lower() {
        let height = |h: f32| [Vec3::new(0.0, 0.0, h), Vec3::new(60.0, 0.0, h), Vec3::new(0.0, 60.0, h)];
        let mut part = blackbox_roads::Heights::default();
        part.triangle(height(30.0));
        let joined = HeightField::default();
        joined.add(part);
        let sheet = HeliSheet::new(vec![Triangle {
            plane: [glam::Vec2::ZERO, glam::Vec2::new(10.0, 0.0), glam::Vec2::new(0.0, 10.0)],
            height: [100.0; 3],
        }]);
        let floor = HeliFloor { sheet: Some(sheet), joined: Some(Arc::new(joined)) };
        assert_eq!(floor.elevation(-2.0, 2.0), Some(100.0), "the track's own is higher");
        assert!(floor.elevation(-20.0, 20.0).is_some_and(|h| (30.0..60.0).contains(&h)), "beyond it");
        assert!(floor.floor(500.0, 0.0).is_none());
    }
}

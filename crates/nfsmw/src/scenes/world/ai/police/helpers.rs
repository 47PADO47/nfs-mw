//! The helicopter's frames and the chase's per-level lookups: how the physics frame becomes the render frame, the
//! player as the helicopter sees it, and the track's height sheet as its floor. Child of police, so it reads the
//! level tables of the parent directly.

use std::cell::Cell;
use std::sync::Arc;

use blackbox_pursuit::helicopter::behaviour::Player;
use blackbox_pursuit::helicopter::control::{Floor, Heights};
use blackbox_roads::{HeightField, HeliSheet, HeliSurface, HeliTriangle};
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
    sheet: Option<HeliSheet>,
    joined: Option<Arc<HeightField>>,
    destination: Cell<Option<HeliTriangle>>,
    ahead: Cell<Option<HeliTriangle>>,
    work: Cell<Option<HeliTriangle>>,
}

impl HeliFloor {
    pub(super) fn new(sheet: Option<HeliSheet>, joined: Option<Arc<HeightField>>) -> Self {
        Self { sheet, joined, ..Self::default() }
    }

    pub(super) fn clear_probes(&self) {
        self.destination.set(None);
        self.ahead.set(None);
        self.work.set(None);
    }

    /// Without either sheet the helicopter keeps a flat floor.
    pub(super) fn is_known(&self) -> bool {
        self.sheet.is_some() || self.joined.is_some()
    }

    fn higher(&self, at: glam::Vec2, own: Option<HeliSurface>) -> Option<HeliSurface> {
        let joined = self.joined.as_ref().and_then(|heights| heights.surface(at));
        own.into_iter().chain(joined).max_by(|a, b| a.height.total_cmp(&b.height))
    }
}

/// The destination and both lead points track separate triangles between flight steps.
/// Search still uses the full height sheet.
pub(super) struct FlightTerrain<'a> {
    pub(super) floor: &'a HeliFloor,
    pub(super) heli_section: &'a dyn Fn([f32; 2]) -> Option<u32>,
}

impl FlightTerrain<'_> {
    fn sample(&self, x: f32, z: f32, cache: &Cell<Option<HeliTriangle>>) -> Option<Floor> {
        let at = glam::Vec2::new(z, -x);
        let own = self.floor.sheet.as_ref().and_then(|sheet| {
            let mut last = cache.get();
            let surface = sheet.probe(at, &mut last, || (self.heli_section)(at.to_array()));
            cache.set(last);
            surface
        });
        let surface = self.floor.higher(at, own)?;
        let n = surface.normal;
        Some(Floor { height: surface.height, normal: Vec3::new(-n.y, n.z, n.x) })
    }
}

impl Heights for FlightTerrain<'_> {
    fn elevation(&self, x: f32, z: f32) -> Option<f32> {
        let at = glam::Vec2::new(z, -x);
        let own = self.floor.sheet.as_ref();
        if self.floor.joined.is_none() {
            return own?.elevation(at);
        }
        self.floor.higher(at, own.and_then(|sheet| sheet.surface(at))).map(|s| s.height)
    }

    fn destination_height(&self, x: f32, z: f32) -> Option<f32> {
        self.sample(x, z, &self.floor.destination).map(|surface| surface.height)
    }

    fn floor(&self, x: f32, z: f32) -> Option<Floor> {
        self.sample(x, z, &self.floor.ahead)
    }

    fn work_floor(&self, x: f32, z: f32) -> Option<Floor> {
        self.sample(x, z, &self.floor.work)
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
        };
        assert_eq!(to_body(&view).velocity, Vec3::from_array(space::to_physics(velocity)));
        assert_ne!(to_body(&view).velocity, to_body(&view).forward * view.speed);
    }

    #[test]
    fn helicopter_probes_keep_separate_triangles_until_a_new_flight() {
        let triangle = Triangle { plane: [glam::Vec2::ZERO, glam::Vec2::X, glam::Vec2::Y], height: [10.0; 3] };
        let ground = HeliFloor::new(Some(HeliSheet::from_sections([(7, vec![triangle])])), None);
        let loaded = Cell::new(Some(7));
        let terrain = FlightTerrain { floor: &ground, heli_section: &|_| loaded.get() };
        assert!(terrain.work_floor(-0.2, 0.1).is_some());
        loaded.set(None);
        assert!(terrain.floor(-0.2, 0.1).is_none());
        assert_eq!(terrain.destination_height(-0.2, 0.1), None);
        assert!(terrain.work_floor(-0.2, 0.2).is_some());
        ground.clear_probes();
        assert!(terrain.work_floor(-0.2, 0.2).is_none());
        assert_eq!(terrain.elevation(-0.25, 0.25), Some(10.0));
    }

    #[test]
    fn sheet_floor_rotates_the_same_triangle_normal_into_physics_space() {
        let sheet = HeliSheet::new(vec![Triangle {
            plane: [glam::Vec2::ZERO, glam::Vec2::new(10.0, 0.0), glam::Vec2::new(0.0, 10.0)],
            height: [0.0, 10.0, 0.0],
        }]);
        let ground = HeliFloor::new(Some(sheet), None);
        let sheet = FlightTerrain { floor: &ground, heli_section: &|_| None };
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
        let ground = HeliFloor::new(Some(sheet), Some(Arc::new(joined)));
        let floor = FlightTerrain { floor: &ground, heli_section: &|_| None };
        assert_eq!(floor.elevation(-2.0, 2.0), Some(100.0), "the track's own is higher");
        assert!(floor.elevation(-20.0, 20.0).is_some_and(|h| (30.0..60.0).contains(&h)), "beyond it");
        assert!(floor.floor(500.0, 0.0).is_none());
    }
}

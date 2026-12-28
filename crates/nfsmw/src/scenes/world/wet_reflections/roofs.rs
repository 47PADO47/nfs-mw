//! The roads that lie under a roof, which the renderer keeps dry (`docs/specs/enhanced-wet-surfaces.md`).

use blackbox_gfx::{FogShelter, MAX_SHELTERED_ROADS, ShelteredRoad};
use glam::{Vec2, Vec3};

use super::super::{WorldScene, effects::fog_shelters};
use super::WetRoad;

/// Roofs further away than this are too small to see under, metres.
const REACH: f32 = 700.0;
/// The same for the scenery under them: every wet pixel tests each roof it gets.
const SCENERY_REACH: f32 = 250.0;

impl WetRoad {
    pub fn with_roofs(roofs: Vec<ShelteredRoad>) -> Self {
        let mut road = Self::default();
        road.roofs = roofs;
        road
    }

    /// The roofed roads nearest to the camera, as many as the renderer takes. None while the road is dry anyway.
    pub fn roofs_near(&self, camera: Vec3) -> Vec<ShelteredRoad> {
        if self.water().dampness <= 0.0 {
            return Vec::new();
        }
        let far = |road: &ShelteredRoad| distance(road, camera.truncate());
        let mut near: Vec<(f32, ShelteredRoad)> =
            self.roofs.iter().map(|road| (far(road), *road)).filter(|(far, _)| *far < REACH).collect();
        if near.len() > MAX_SHELTERED_ROADS {
            near.select_nth_unstable_by(MAX_SHELTERED_ROADS, |a, b| a.0.total_cmp(&b.0));
            near.truncate(MAX_SHELTERED_ROADS);
        }
        near.into_iter().map(|(_, road)| road).collect()
    }
}

impl WorldScene {
    /// The tunnels, garages and overpasses near the camera, for the scenery under them. None while it is dry anyway.
    pub(super) fn rain_roofs(&self, aspect: f32) -> Vec<FogShelter> {
        if self.wet_road.water().dampness <= 0.0 {
            return Vec::new();
        }
        fog_shelters(&self.camera_environment.regions, self.gameplay_lens(aspect).position, SCENERY_REACH)
    }
}

/// From a place to a road on the map, metres.
fn distance(road: &ShelteredRoad, from: Vec2) -> f32 {
    let [a, b] = road.ends.map(|end| Vec3::from_array(end).truncate());
    let t = ((from - a).dot(b - a) / (b - a).length_squared().max(1e-3)).clamp(0.0, 1.0);
    from.distance(a.lerp(b, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wet_road_hands_over_the_nearest_roofs_and_a_dry_one_none() {
        let road = |x: f32| ShelteredRoad {
            ends: [[x, 0.0, 0.0], [x + 10.0, 0.0, 0.0]],
            depths: [0.0, 10.0],
            half_width: 8.0,
            half_height: 3.5,
        };
        let mut wet = WetRoad::with_roofs((0..60).map(|k| road(10.0 * k as f32)).chain([road(5000.0)]).collect());
        assert!(wet.roofs_near(Vec3::ZERO).is_empty(), "nothing to keep dry");
        wet.wetness = 1.0;
        let near = wet.roofs_near(Vec3::new(300.0, 0.0, 0.0));
        assert_eq!(near.len(), MAX_SHELTERED_ROADS);
        assert!(near.iter().all(|road| (road.ends[0][0] - 300.0).abs() < 200.0), "the nearest ones");
        wet.roofs.drain(..60);
        assert!(wet.roofs_near(Vec3::ZERO).is_empty(), "too far away to see");
    }
}

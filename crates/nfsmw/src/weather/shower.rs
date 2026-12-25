//! The enhanced falling rain: streaks that stand in the world, in three layers of depth around the camera
//! (`docs/rain.md`). It replaces the original's camera-bound drops (`drops.rs`) while the enhanced wet surfaces are on.
//!
//! A drop has a place in a box that repeats in every direction, so the camera drives through the rain and none of it is
//! made or thrown away. A streak is the path of a drop, as the moving camera sees it, over the time a shutter is open.
use blackbox_roads::TrackZone;
use glam::Vec3;

use super::drops::random;

/// Metres a drop falls in a second; the wind leans all of it the same way.
const FALL: Vec3 = Vec3::new(1.1, 0.5, -9.0);
/// Seconds the shutter is open.
const SHUTTER: f32 = 1.0 / 30.0;
/// The longest streak in metres: above it a fast car would drive through lines instead of rain.
const LONGEST: f32 = 0.8;

struct Layer {
    /// Drops in the heaviest rain.
    drops: usize,
    /// Sides of the box they fall in, metres.
    size: Vec3,
    half_width: f32,
    opacity: f32,
}

/// Close drops are few and clear, distant ones many and faint: they thicken the air rather than draw lines.
const LAYERS: [Layer; 3] = [
    Layer { drops: 1260, size: Vec3::new(14.0, 14.0, 9.0), half_width: 0.0054, opacity: 1.0 },
    Layer { drops: 2700, size: Vec3::new(38.0, 38.0, 18.0), half_width: 0.0128, opacity: 0.83 },
    Layer { drops: 3300, size: Vec3::new(100.0, 100.0, 36.0), half_width: 0.033, opacity: 0.57 },
];

pub struct Streak {
    pub corners: [Vec3; 4],
    pub middle: Vec3,
    /// 0 to 1, before the light on it.
    pub opacity: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shower {
    /// Every drop's place in its box, as shares of the sides, layer after layer.
    places: Vec<Vec3>,
    /// How far all of it has fallen, wrapped to each layer's box.
    fallen: [Vec3; 3],
    velocity: Vec3,
    amount: f32,
}

impl Default for Shower {
    fn default() -> Self {
        let mut seed = 0x51F1_5EED;
        let count = LAYERS.iter().map(|layer| layer.drops).sum();
        let places = (0..count).map(|_| Vec3::from_array([(); 3].map(|()| random(&mut seed)))).collect();
        Self { places, fallen: [Vec3::ZERO; 3], velocity: Vec3::ZERO, amount: 0.0 }
    }
}

impl Shower {
    /// `moved` is how far the camera went in this step.
    pub fn update(&mut self, dt: f32, moved: Vec3, amount: f32) {
        self.amount = amount.clamp(0.0, 1.0);
        // A cut to another place is not a movement.
        self.velocity = if moved.length() < 20.0 { moved / dt } else { Vec3::ZERO };
        for (fallen, layer) in self.fallen.iter_mut().zip(&LAYERS) {
            *fallen = (*fallen + FALL * dt).rem_euclid(layer.size);
        }
    }

    /// The streaks around `camera`, but none under the roofs in `shelters`. `pixel` is the width of a pixel one metre away.
    pub fn streaks(&self, camera: Vec3, pixel: f32, shelters: &[&TrackZone], mut out: impl FnMut(Streak)) {
        if self.amount <= 0.0 {
            return;
        }
        // Light rain is fewer, smaller drops.
        let share = self.amount.powf(1.3);
        let thin = 0.6 + 0.4 * self.amount.sqrt();
        let path = (FALL - self.velocity) * SHUTTER;
        let path = path.clamp_length_max(LONGEST);
        // A drop that is drawn out covers each place for a shorter time.
        let smear = (FALL.length() * SHUTTER / path.length().max(1e-3)).min(1.0).powf(0.35);
        let mut places = self.places.as_slice();
        for (layer, fallen) in LAYERS.iter().zip(self.fallen) {
            let (own, rest) = places.split_at(layer.drops);
            places = rest;
            for place in own.iter().take((share * layer.drops as f32) as usize) {
                let half = layer.size * 0.5;
                let offset = (*place * layer.size + fallen - camera).rem_euclid(layer.size) - half;
                let at = camera + offset;
                // Drops leave and enter the box unseen.
                let rim = (Vec3::ONE - offset.abs() / half).min_element();
                let distance = offset.length();
                // One right before the camera would be a bar across the picture.
                let near = ((distance - 1.5) / 2.5).clamp(0.0, 1.0);
                let shown = (rim * 5.0).min(1.0) * near;
                if shown <= 0.0 || shelters.iter().any(|zone| covers(zone, at)) {
                    continue;
                }
                let width = layer.half_width * thin;
                let drawn = width.max(distance * pixel);
                let axis = path * (0.35 + 0.3 * place.x);
                let Some(side) = axis.cross(offset).try_normalize() else { continue };
                let side = side * drawn;
                out(Streak {
                    corners: [at - axis - side, at - axis + side, at + axis + side, at + axis - side],
                    middle: at,
                    opacity: layer.opacity * shown * smear * (width / drawn) * (0.6 + 0.4 * place.y),
                });
            }
        }
    }
}

/// Whether `zone` is a roof over `at`.
fn covers(zone: &TrackZone, at: Vec3) -> bool {
    (zone.elevation == 0.0 || zone.elevation >= at.z) && zone.contains(at.truncate())
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;

    const PIXEL: f32 = 0.0007;

    fn streaks(shower: &Shower, camera: Vec3, shelters: &[&TrackZone]) -> Vec<Streak> {
        let mut out = Vec::new();
        shower.streaks(camera, PIXEL, shelters, |streak| out.push(streak));
        out
    }

    #[test]
    fn drizzle_is_far_less_rain_than_a_downpour_and_dry_weather_none() {
        let mut shower = Shower::default();
        let mut count = |amount| {
            shower.update(1.0 / 60.0, Vec3::ZERO, amount);
            streaks(&shower, Vec3::ZERO, &[]).len()
        };
        assert_eq!(count(0.0), 0);
        let (light, heavy) = (count(0.2), count(1.0));
        assert!(light > 100 && light * 6 < heavy, "{light} {heavy}");
    }

    #[test]
    fn the_rain_stands_in_the_world_while_the_camera_drives_through_it() {
        let mut shower = Shower::default();
        let camera = Vec3::new(-4356.0, 1440.0, 62.0);
        shower.update(1.0 / 60.0, Vec3::ZERO, 1.0);
        let before = streaks(&shower, camera, &[]);
        let after = streaks(&shower, camera + Vec3::X * 1.2, &[]);
        let same = before.iter().filter(|a| after.iter().any(|b| a.middle.distance(b.middle) < 0.01)).count();
        assert!(same * 10 > before.len() * 8, "{same} of {}", before.len());
    }

    #[test]
    fn streaks_stay_short_at_any_speed_and_a_cut_does_not_smear() {
        let mut shower = Shower::default();
        for moved in [0.0, 0.4, 1.3, 500.0] {
            shower.update(1.0 / 60.0, Vec3::X * moved, 1.0);
            let longest = streaks(&shower, Vec3::ZERO, &[])
                .iter()
                .map(|s| s.corners[0].distance(s.corners[3]))
                .fold(0.0, f32::max);
            assert!(longest > 0.05 && longest < 1.1, "{moved}: {longest}");
        }
    }

    #[test]
    fn no_rain_falls_under_a_roof_but_it_does_above_and_beside_it() {
        let zone = TrackZone {
            kind: 3,
            position: Vec2::ZERO,
            direction: Vec2::X,
            elevation: 3.0,
            visit_info: 0,
            data: [0; 4],
            bbox_min: Vec2::splat(-10.0),
            bbox_max: Vec2::splat(10.0),
            polygon: vec![Vec2::splat(-10.0), Vec2::new(10.0, -10.0), Vec2::splat(10.0), Vec2::new(-10.0, 10.0)],
        };
        let mut shower = Shower::default();
        shower.update(1.0 / 60.0, Vec3::ZERO, 1.0);
        let all = streaks(&shower, Vec3::ZERO, &[&zone]);
        let inside = |s: &&Streak| s.middle.truncate().abs().max_element() < 10.0;
        assert!(all.iter().filter(inside).all(|s| s.middle.z > 3.0));
        assert!(all.iter().filter(inside).count() > 10 && all.iter().any(|s| !inside(&s)));
    }
}

//! Thin steam over a warm road just after the rain (`docs/weather-modes.md`): wisps that rise and drift with the wind.
use blackbox_gfx::{EffectLayer, EffectVertex};
use glam::Vec3;

use super::super::WorldScene;
use super::rain_splash::ground_query;
use crate::viewer::camera::Lens;

/// The most wisps at once, and how many a second replace them.
const POOL: usize = 110;
const RATE: f32 = 26.0;
/// How near and how far from the camera they rise, metres, and how far to the side of where it looks.
const REACH: [f32; 2] = [7.0, 75.0];
const SPREAD: f32 = 0.55;
/// Metres a second upwards.
const RISE: f32 = 0.22;
/// How much of what is behind the thickest wisp it hides.
const COVER: f32 = 0.27;
/// The share of it that is left without the sun: the road stays warm for a while.
const SHADE: f32 = 0.35;

struct Wisp {
    at: Vec3,
    /// Half its width and height, metres.
    size: [f32; 2],
    age: f32,
    life: f32,
    seed: f32,
    /// Whether it lies on a road. The others keep their place, so that a short road does not get the steam of a long one.
    grounded: bool,
}

#[derive(Default)]
pub(in crate::scenes::world) struct Steam {
    wisps: Vec<Wisp>,
    due: f32,
    random: u32,
    amount: f32,
}

impl Steam {
    fn random(&mut self) -> f32 {
        self.random = self.random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.random >> 8) as f32 / 16_777_216.0
    }

    /// `amount` of steam, 0 to 1. `ground` gives the height of the road below a point.
    fn step(
        &mut self,
        dt: f32,
        amount: f32,
        view: (Vec3, Vec3),
        wind: Vec3,
        ground: impl Fn(f32, f32, f32, f32) -> Option<f32>,
    ) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.amount += (amount.clamp(0.0, 1.0) - self.amount) * (1.0 - (-dt / 1.5).exp());
        let (camera, forward) = view;
        self.wisps.retain_mut(|wisp| {
            wisp.age += dt;
            wisp.at += (wind * 0.5 + Vec3::Z * RISE) * dt;
            // A fast car leaves them behind.
            wisp.age < wisp.life && (wisp.at - camera).dot(forward) > -10.0
        });
        if self.amount < 0.01 {
            self.due = 0.0;
            return;
        }
        // A car at speed needs the road ahead filled as fast as it uses it up.
        let missing = (POOL - self.wisps.len()) as f32 / POOL as f32;
        self.due = (self.due + dt * RATE * (1.0 + 6.0 * missing)).min(6.0);
        let ahead = forward.truncate().normalize_or(glam::Vec2::X);
        while self.due >= 1.0 && self.wisps.len() < POOL {
            self.due -= 1.0;
            let far = REACH[0] + (REACH[1] - REACH[0]) * self.random();
            let side = (self.random() * 2.0 - 1.0) * SPREAD * far;
            let at = camera.truncate() + ahead * far + ahead.perp() * side;
            let height = ground(at.x, at.y, camera.z + 8.0, camera.z - 14.0);
            let width = 1.3 + 1.6 * self.random();
            let life = 3.5 + 3.0 * self.random();
            let seed = 1.0 + 60.0 * self.random();
            // A view that is there already has steam of every age.
            let age = self.random() * life * 0.5 * missing;
            let size = [width, width * (0.38 + 0.25 * self.random())];
            let at = Vec3::new(at.x, at.y, height.unwrap_or(camera.z) + size[1] * 0.6);
            self.wisps.push(Wisp { at, size, age, life, seed, grounded: height.is_some() });
        }
    }

    pub(super) fn draw(&self, light: Vec3, camera: Vec3, forward: Vec3, out: &mut Vec<EffectVertex>) {
        let colour = (light.min(Vec3::ONE) * 255.0).to_array().map(|channel| channel as u8);
        let mut order: Vec<_> = self
            .wisps
            .iter()
            .filter(|wisp| wisp.grounded)
            .map(|wisp| (wisp.at.distance_squared(camera), wisp))
            .collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0));
        let right = forward.cross(Vec3::Z).normalize_or(Vec3::X);
        for (distance, wisp) in order {
            let t = wisp.age / wisp.life;
            // What drifts into the lens would be a flat veil.
            let near = ((distance.sqrt() - 3.0) / 6.0).clamp(0.0, 1.0);
            let shown = (t / 0.3).min(1.0) * (1.0 - t).min(0.5) * 2.0 * near * self.amount * COVER;
            let alpha = (shown.min(1.0) * 255.0) as u8;
            if alpha == 0 {
                continue;
            }
            let grown = 0.7 + 0.6 * t;
            let (x, y) = (right * wisp.size[0] * grown, Vec3::Z * wisp.size[1] * grown);
            let corners = [wisp.at - x + y, wisp.at + x + y, wisp.at + x - y, wisp.at - x - y];
            let [red, green, blue] = colour;
            EffectLayer::particle_quad(out, corners, [red, green, blue, alpha], [wisp.age * 0.35, wisp.seed]);
        }
    }
}

impl WorldScene {
    /// `open` when the road here lies under the sky.
    pub(in crate::scenes::world) fn step_steam(&mut self, lens: &Lens, open: bool, dt: f32) {
        let fresh = if open { self.wet_road.fresh } else { 0.0 };
        let sun = (self.sun.preset_height() / 0.3).clamp(0.0, 1.0) * (1.0 - self.moonlight[0].clamp(0.0, 1.0));
        let amount = fresh * (SHADE + (1.0 - SHADE) * sun);
        let wind = self.rain.wind();
        let ground = ground_query(self.residency.collision());
        self.city_weather.steam.step(dt, amount, (lens.position, lens.forward), wind, ground);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(steam: &mut Steam, amount: f32, seconds: f32) -> usize {
        for _ in 0..(seconds * 60.0) as usize {
            steam.step(1.0 / 60.0, amount, (Vec3::Z * 2.0, Vec3::X), Vec3::Y, |_, _, _, _| Some(0.0));
        }
        let mut out = Vec::new();
        steam.draw(Vec3::ONE, Vec3::Z * 2.0, Vec3::X, &mut out);
        out.len() / 6
    }

    #[test]
    fn steam_rises_from_the_road_ahead_and_is_gone_when_it_has_dried() {
        let mut steam = Steam::default();
        assert_eq!(run(&mut steam, 0.0, 2.0), 0);
        let shown = run(&mut steam, 1.0, 6.0);
        assert!((POOL / 3..=POOL).contains(&shown), "{shown}");
        assert!(steam.wisps.iter().all(|wisp| wisp.at.x > 0.0 && wisp.at.z < 3.0));
        assert_eq!(run(&mut steam, 0.0, 12.0), 0);
    }

    #[test]
    fn no_road_no_steam() {
        let mut steam = Steam::default();
        steam.step(1.0, 1.0, (Vec3::ZERO, Vec3::X), Vec3::ZERO, |_, _, _, _| None);
        let mut out = Vec::new();
        steam.draw(Vec3::ONE, Vec3::ZERO, Vec3::X, &mut out);
        assert!(!steam.wisps.is_empty() && out.is_empty());
    }
}

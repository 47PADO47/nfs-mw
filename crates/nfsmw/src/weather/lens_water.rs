//! The enhanced water on the camera's lens (`docs/rain.md`): drops that land, sit, grow together, run and dry.
//! It replaces the original's (`lens.rs`) while the enhanced wet surfaces are on.
//!
//! Places and sizes are in heights of the picture, from its top left corner.
use glam::Vec2;

use super::drops::random;

/// Drops that land in a second in the heaviest rain, and in the spray of a car right ahead.
const LANDING: [f32; 2] = [11.0, 7.0];
const MOST: usize = 140;
/// Seconds until a middling drop has dried in the rain, and how much faster it goes without any.
const DRIES: f32 = 6.5;
const DRY_AIR: f32 = 3.0;
/// Radius from which a drop runs when the camera stands still. Smaller ones hold on to the glass.
const HOLD: f32 = 0.0105;
/// The most that air and turns push a drop, heights a second.
const PUSH: f32 = 0.45;
/// Seconds of rain that make a lens as wet as it gets.
const SOAK: f32 = 8.0;

/// What acts on the lens during a step.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LensAir {
    /// 0 to 1, and none under a roof.
    pub rain: f32,
    /// 0 to 1: water that a car ahead throws up.
    pub spray: f32,
    /// How fast the camera goes, metres a second.
    pub speed: f32,
    /// What pushes water to the right of the picture, metres a second squared: turns and the wind.
    pub aside: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LensDrop {
    pub at: Vec2,
    radius: f32,
    pub velocity: Vec2,
    /// 1 when fresh, 0 when dried up.
    wet: f32,
    runs: bool,
    /// How far it ran since it last left a bead, and after how much it leaves the next.
    since: f32,
    next: f32,
    /// 0 to 1: its own shape.
    pub shape: f32,
}

impl LensDrop {
    pub fn radius(&self) -> f32 {
        self.radius * (0.65 + 0.35 * self.wet)
    }
    pub fn opacity(&self) -> f32 {
        (self.wet * 3.0).min(1.0)
    }
}

#[derive(Debug, Clone)]
pub struct LensWater {
    drops: Vec<LensDrop>,
    /// The width of the picture.
    aspect: f32,
    seed: u32,
    /// Drops that are due, with the part of the next.
    due: f32,
}

impl Default for LensWater {
    fn default() -> Self {
        Self { drops: Vec::new(), aspect: 16.0 / 9.0, seed: 0x2C6E_91D3, due: 0.0 }
    }
}

/// The radius of the drop that two make together.
fn joined(a: f32, b: f32) -> f32 {
    (a.powi(3) + b.powi(3)).cbrt()
}

impl LensWater {
    pub fn drops(&self) -> &[LensDrop] {
        &self.drops
    }

    pub fn aspect(&self) -> f32 {
        self.aspect
    }

    pub fn set_aspect(&mut self, aspect: f32) {
        if aspect.is_finite() && aspect > 0.0 {
            self.aspect = aspect;
        }
    }

    /// The lens of a camera that has been in this air for a while.
    pub fn soak(&mut self, air: LensAir) {
        self.drops.clear();
        if air.rain > 0.0 {
            for _ in 0..(SOAK * 20.0) as usize {
                self.step(1.0 / 20.0, air);
            }
        }
    }

    pub fn step(&mut self, dt: f32, air: LensAir) {
        let dt = dt.min(0.1);
        self.due += (LANDING[0] * air.rain.clamp(0.0, 1.0).powf(0.8) + LANDING[1] * air.spray.clamp(0.0, 1.0)) * dt;
        while self.due >= 1.0 {
            self.due -= 1.0;
            self.land(air.rain.max(air.spray));
        }
        self.dry(dt, air.rain.max(air.spray) <= 0.0);
        self.push(dt, air);
        let aspect = self.aspect;
        self.drops.retain(|drop| {
            let r = drop.radius;
            drop.wet > 0.0 && drop.at.x > -r && drop.at.x < aspect + r && drop.at.y > -r && drop.at.y < 1.0 + r
        });
    }

    fn random(&mut self) -> f32 {
        random(&mut self.seed)
    }

    /// 0 in the middle of the picture, where the road and the car are, 1 towards its edges.
    fn aside(&self, at: Vec2) -> f32 {
        let from = Vec2::new(at.x / self.aspect - 0.5, at.y - 0.55).length() * 2.0;
        let share = ((from - 0.3) / 0.65).clamp(0.0, 1.0);
        share * share * (3.0 - 2.0 * share)
    }

    /// One more drop, on the glass or into another. Few land in the middle, and those are small.
    fn land(&mut self, rain: f32) {
        let at = Vec2::new(self.random() * self.aspect, self.random());
        let aside = self.aside(at);
        if self.random() > 0.12 + 0.88 * aside || self.drops.len() >= MOST {
            return;
        }
        let largest = 0.006 + 0.007 * rain.clamp(0.0, 1.0);
        let radius = (0.0024 + largest * self.random().powi(3)) * (0.55 + 0.45 * aside);
        if let Some(under) = self.drops.iter_mut().find(|d| d.at.distance(at) < (d.radius + radius) * 0.8) {
            under.radius = joined(under.radius, radius);
            under.wet = 1.0;
            return;
        }
        self.add(at, radius, 1.0);
    }

    fn add(&mut self, at: Vec2, radius: f32, wet: f32) {
        let (next, shape) = (1.0 + 2.5 * self.random(), self.random());
        self.drops.push(LensDrop { at, radius, velocity: Vec2::ZERO, wet, runs: false, since: 0.0, next, shape });
    }

    fn dry(&mut self, dt: f32, no_rain: bool) {
        for i in 0..self.drops.len() {
            // Water in the middle goes sooner, so that nothing stays before the road.
            let middle = 1.0 + 1.5 * (1.0 - self.aside(self.drops[i].at));
            let drop = &mut self.drops[i];
            let air = if no_rain { DRY_AIR } else { 1.0 };
            drop.wet -= dt * middle * air / (DRIES * (drop.radius / 0.006).clamp(0.3, 2.0).sqrt());
        }
    }

    /// Large drops run down and are blown outwards. They take in what lies in their way and leave beads behind.
    fn push(&mut self, dt: f32, air: LensAir) {
        let speed = (air.speed / 70.0).clamp(0.0, 1.0);
        let hold = HOLD * (1.0 - 0.4 * speed);
        let mut i = 0;
        while i < self.drops.len() {
            let mut drop = self.drops[i];
            drop.runs = drop.radius > if drop.runs { hold * 0.6 } else { hold };
            if !drop.runs {
                self.drops[i].runs = false;
                self.drops[i].velocity = Vec2::ZERO;
                i += 1;
                continue;
            }
            // The air parts before the lens: it blows water away from the middle.
            let out = Vec2::new(drop.at.x / self.aspect - 0.5, drop.at.y - 0.45) * 2.0;
            let force = Vec2::new(air.aside * 0.012, 0.13) + out * 0.42 * speed.powf(1.5);
            // Glass is not equally clean everywhere: it sticks, and slips on.
            let grip = 0.35 + 0.65 * (drop.at.dot(Vec2::new(37.0, 53.0)) + drop.shape * 40.0).sin().abs();
            let wander = Vec2::new((drop.at.y * 61.0 + drop.shape * 9.0).sin() * 0.3, 0.0) * force.length();
            let heavy = (drop.radius / hold).clamp(0.5, 1.6);
            let wanted = ((force + wander) * grip * heavy).clamp_length_max(PUSH);
            drop.velocity += (wanted - drop.velocity) * (dt * 7.0).min(1.0);
            let went = drop.velocity * dt;
            drop.at += went;
            drop.since += went.length();
            if air.rain.max(air.spray) > 0.0 {
                drop.wet = drop.wet.max(0.6);
            }
            self.drops[i] = drop;
            self.swallow(i);
            let drop = self.drops[i];
            if drop.since > drop.next * drop.radius {
                self.leave_bead(i);
            }
            i += 1;
        }
    }

    fn swallow(&mut self, by: usize) {
        let mut a = self.drops[by];
        for (_, b) in self.drops.iter_mut().enumerate().filter(|(other, b)| *other != by && b.wet > 0.0) {
            // What lies behind it are its own beads.
            let ahead = (b.at - a.at).dot(a.velocity) >= 0.0;
            if ahead && a.at.distance(b.at) < (a.radius + b.radius) * 0.75 {
                a.radius = joined(a.radius, b.radius).min(HOLD * 1.7);
                b.wet = 0.0;
                b.radius = 0.0;
            }
        }
        self.drops[by] = a;
    }

    fn leave_bead(&mut self, from: usize) {
        let (size, side, next) = (self.random(), self.random() - 0.5, self.random());
        let drop = &mut self.drops[from];
        drop.since = 0.0;
        drop.next = 0.9 + 2.6 * next;
        let bead = drop.radius * (0.14 + 0.22 * size);
        // More stays on the glass than the beads show.
        drop.radius = (drop.radius.powi(3) - 2.0 * bead.powi(3)).max(0.0).cbrt();
        let back = drop.velocity.normalize_or(Vec2::Y) * drop.radius;
        let at = drop.at - back * 1.1 + back.perp() * side * 0.7;
        if self.drops.len() < MOST {
            self.add(at, bead, 0.55);
        }
    }
}

#[cfg(test)]
#[path = "lens_water_tests.rs"]
mod tests;

//! Bounded deterministic smoke, including time-based stationary burnout emission.

use std::collections::VecDeque;

use crate::settings::{SmokeQuality, SmokeTint};
use blackbox_gfx::{EffectLayer, EffectVertex};
use glam::Vec3;

use super::smoke_body::{SmokeBody, SmokeLight};
use super::tint;
use super::{Contact, MAX_HIGH_PARTICLES, MAX_PARTICLES};

/// The colour of the game's own smoke (red, green, blue).
pub(super) const BASE_COLOR: [u8; 3] = [172, 174, 177];
/// The speed, in metres a second, from which a wheel lays its full smoke; a standing car's is thinner and leaves its
/// tyre backwards, so the car stays readable.
const ROLLING: f32 = 9.0;
/// The share of the smoke's opacity a standing car keeps.
const STANDING: f32 = 0.5;
/// How fast the throw of the tyre dies in the air, and how fast warm smoke takes up its rise, per second.
const DRAG: f32 = 1.8;
const LIFT: f32 = 1.1;
/// How fast a puff may appear or go beside a car, per second.
const SHOW_RATE: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Particle {
    position: Vec3,
    velocity: Vec3,
    size: f32,
    age: f32,
    life: f32,
    opacity: f32,
    seed: f32,
    /// What the colour mode reads of the moment the puff was born (`tint::level_of`).
    level: f32,
    /// The rise the puff drifts towards, metres a second.
    rise: f32,
    /// 0 for a puff inside a car, 1 in the open.
    shown: f32,
}

impl Particle {
    fn radius(&self) -> f32 {
        self.size + self.age * 0.52
    }
}

pub(super) struct Smoke {
    pub quality: SmokeQuality,
    tint: SmokeTint,
    /// Seconds of smoke time, which turns the rainbow.
    clock: f32,
    particles: VecDeque<Particle>,
    // Wheel credit is fractional. A quiet wheel on another car must not clear it.
    emission: [f32; 4],
    cast: Vec<[f32; 4]>,
    pub emitted: u64,
    /// The wind at the height of the tyres, metres a second.
    pub wind: Vec3,
    order: Vec<usize>,
    /// The cars near the smoke, in the order the scene gives them.
    bodies: Vec<SmokeBody>,
}

impl Default for Smoke {
    fn default() -> Self {
        Self {
            quality: SmokeQuality::Standard,
            tint: SmokeTint::default(),
            clock: 0.0,
            particles: VecDeque::with_capacity(MAX_PARTICLES),
            emission: [0.0; 4],
            cast: Vec::new(),
            emitted: 0,
            wind: Vec3::ZERO,
            order: Vec::with_capacity(MAX_PARTICLES),
            bodies: Vec::new(),
        }
    }
}

impl Smoke {
    pub fn set_quality(&mut self, quality: SmokeQuality) {
        if self.quality == quality {
            return;
        }
        self.quality = quality;
        self.clear();
        let limit = self.limit();
        self.particles.reserve(limit);
        self.order.reserve(limit);
    }

    pub fn set_tint(&mut self, tint: SmokeTint) {
        self.tint = tint;
    }

    pub fn limit(&self) -> usize {
        match self.quality {
            SmokeQuality::Standard => MAX_PARTICLES,
            SmokeQuality::High => MAX_HIGH_PARTICLES,
        }
    }
    pub fn len(&self) -> usize {
        self.particles.len()
    }

    pub fn oldest(&self) -> f32 {
        self.particles.iter().map(|p| p.age).fold(0.0, f32::max)
    }

    pub fn clear(&mut self) {
        self.particles.clear();
        self.disconnect();
    }

    pub fn disconnect(&mut self) {
        self.emission = [0.0; 4];
        self.cast.clear();
    }

    pub fn set_bodies(&mut self, bodies: impl Iterator<Item = SmokeBody>) {
        self.bodies.clear();
        if !self.particles.is_empty() {
            self.bodies.extend(bodies);
        }
    }

    pub fn age(&mut self, dt: f32) {
        self.clock = (self.clock + dt) % 3600.0;
        for p in &mut self.particles {
            p.age += dt;
            let drift = (-DRAG * dt).exp();
            p.velocity.x = self.wind.x + (p.velocity.x - self.wind.x) * drift;
            p.velocity.y = self.wind.y + (p.velocity.y - self.wind.y) * drift;
            p.velocity.z += (p.rise - p.velocity.z) * (1.0 - (-LIFT * dt).exp());
            p.position += p.velocity * dt;
            let (radius, lean) = (p.radius(), p.seed.sin());
            let mut open = 1.0_f32;
            for body in &self.bodies {
                open = open.min(body.push(&mut p.position, radius, lean, dt));
            }
            p.shown += (open - p.shown).clamp(-SHOW_RATE * dt, SHOW_RATE * dt);
        }
        self.particles.retain(|p| p.age < p.life && p.position.is_finite());
    }

    /// The scene's ordered car channels and countdown rivals share the bounded live pool.
    pub fn emit_car(&mut self, slot: usize, contacts: [Option<Contact>; 4], velocity: Vec3, dt: f32, haze: bool) {
        if self.cast.len() <= slot {
            self.cast.resize(slot + 1, [0.0; 4]);
        }
        std::mem::swap(&mut self.emission, &mut self.cast[slot]);
        for (i, contact) in contacts.into_iter().enumerate() {
            self.emit_wheel(i, contact, velocity, dt, haze);
        }
        std::mem::swap(&mut self.emission, &mut self.cast[slot]);
    }

    pub fn emit(&mut self, wheel: usize, contact: Option<Contact>, velocity: Vec3, dt: f32) {
        self.emit_wheel(wheel, contact, velocity, dt, false);
    }

    fn emit_wheel(&mut self, wheel: usize, contact: Option<Contact>, velocity: Vec3, dt: f32, haze: bool) {
        let Some(c) = contact.filter(|c| c.smoke > 0.0) else {
            self.emission[wheel] = 0.0;
            return;
        };
        let detailed = self.quality == SmokeQuality::High;
        let level = tint::level_of(self.tint.mode, velocity.length(), c.smoke);
        let standing = 1.0 - (velocity.length() / ROLLING).min(1.0);
        let density = c.smoke * (1.0 - standing * (1.0 - STANDING));
        let rate = if detailed { 70.0 } else { 35.0 };
        // A long frame cannot owe more puffs than the buffer holds.
        self.emission[wheel] = (self.emission[wheel] + c.smoke * rate * dt).min(self.limit() as f32);
        while self.emission[wheel] >= 1.0 {
            self.emission[wheel] -= 1.0;
            let n = self.emitted as f32;
            let vary = (n * 2.399_963).sin();
            let side = c.forward.cross(c.normal).normalize_or_zero();
            // A spinning tyre throws its smoke back along the road; a sliding one leaves it where it passes.
            let thrown = c.forward * (standing * (1.0 - c.slide) * (1.5 + vary.abs()));
            let velocity = velocity * 0.08 - thrown + side * (vary * 0.55) + Vec3::Z * 0.15;
            if self.particles.len() == self.limit() {
                self.particles.pop_front();
            }
            let life = 1.4 + vary.abs() * 0.6;
            // Keep the marks visible through a brief haze. Detailed quality emits twice as often.
            let (life, opacity) = match (haze, detailed) {
                (true, _) => (life * 0.25, 0.09 * density * (35.0 / rate)),
                (false, true) => (life, 0.55 * density),
                (false, false) => (life, 0.36 * density),
            };
            self.particles.push_back(Particle {
                position: c.point + c.normal * 0.12,
                velocity,
                size: if detailed { 0.22 + vary.abs() * 0.12 } else { 0.30 + vary.abs() * 0.14 },
                age: 0.0,
                life,
                opacity,
                seed: n * 2.399_963,
                level,
                rise: 0.55 + vary.abs() * 0.35,
                shown: 1.0,
            });
            self.emitted += 1;
        }
    }

    pub fn geometry(&mut self, camera: Vec3, forward: Vec3, light: &SmokeLight, out: &mut Vec<EffectVertex>) {
        self.order.clear();
        self.order.extend(0..self.particles.len());
        self.order.sort_unstable_by(|&a, &b| {
            let distance = |i: usize| (self.particles[i].position - camera).dot(forward);
            distance(b).total_cmp(&distance(a))
        });
        let right = forward.cross(Vec3::Z).normalize_or(Vec3::X);
        let up = right.cross(forward).normalize_or(Vec3::Z);
        for &i in &self.order {
            let p = self.particles[i];
            let scale = p.radius();
            let fade_in = (p.age / 0.10).min(1.0);
            let alpha = p.opacity * p.shown * fade_in * (1.0 - p.age / p.life).powi(2);
            let angle = if self.quality == SmokeQuality::High { p.seed + p.age * 0.3 } else { 0.0 };
            let (sin, cos) = angle.sin_cos();
            let (r, u) = ((right * cos + up * sin) * scale, (up * cos - right * sin) * scale);
            let corners = [p.position - r - u, p.position + r - u, p.position + r + u, p.position - r + u];
            let own = tint::smoke_rgb(self.tint, BASE_COLOR, tint::rainbow_phase(self.clock, p.position), p.level);
            let lit = light.at(p.position, &self.bodies).to_array();
            let [r, g, b] = std::array::from_fn(|i| (f32::from(own[i]) * lit[i]).round() as u8);
            EffectLayer::particle_quad(out, corners, [r, g, b, (alpha * 255.0) as u8], [p.age, p.seed]);
        }
    }
}

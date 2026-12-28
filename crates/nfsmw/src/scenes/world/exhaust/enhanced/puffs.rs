//! Smoke of the street-race flame: puffs of spent gas that roll out of the fire and drift off with the wind.
use blackbox_gfx::{Fireball, FlameAppearance, FlameBillow, FlameVolume};
use glam::{Mat4, Vec3};

/// Seconds a puff lives.
const LIFE: f32 = 0.42;
const MAX_PUFFS: usize = 4;

#[derive(Default)]
pub(super) struct Puffs {
    live: Vec<Puff>,
    serial: u32,
}

struct Puff {
    age: f32,
    thickness: f32,
    seed: f32,
    /// The pipe it comes from (counted round), or all of them.
    pipe: Option<usize>,
}

impl Puffs {
    pub fn is_empty(&self) -> bool {
        self.live.is_empty()
    }

    pub fn advance(&mut self, dt: f32) {
        self.live.retain_mut(|puff| {
            puff.age += dt;
            puff.age < LIFE
        });
    }

    pub fn add(&mut self, thickness: f32, pipe: Option<usize>) {
        if thickness <= 0.0 {
            return;
        }
        if self.live.len() == MAX_PUFFS {
            self.live.remove(0);
        }
        self.serial = self.serial.wrapping_add(1);
        self.live.push(Puff { age: 0.0, thickness, seed: (self.serial % 97) as f32 * 2.39, pipe });
    }

    /// The smoke of pipe `index`, whose flame is `fire`.
    pub fn smoke(
        &self,
        index: usize,
        fire: &FlameVolume,
        ball: &Fireball,
        wind: Vec3,
        width: f32,
        out: &mut Vec<FlameVolume>,
    ) {
        for puff in self.live.iter().filter(|puff| puff.pipe.is_none_or(|pipe| pipe % 2 == index % 2)) {
            let phase = puff.age / LIFE;
            let seed = puff.seed + fire.seed;
            // It rides the flame out, is caught by the air that passes the car, and rises while it is warm.
            let ride = ball.along((0.25 + 1.6 * phase).min(1.0));
            let caught = wind.clamp_length_max(24.0) * puff.age * phase * 0.55;
            let wobble = Vec3::new(seed.sin(), (seed * 1.7).cos(), (seed * 2.3).sin()) * 0.10 * phase;
            let centre = ball.nozzle + ride + caught + wobble + Vec3::Z * 0.22 * phase;
            let along = (ball.tip + caught).normalize_or(Vec3::X);
            let (side, up) = along.any_orthonormal_pair();
            let diameter = width * (0.34 + 0.66 * phase.sqrt());
            let to_world = Mat4::from_cols(
                (side * diameter).extend(0.0),
                (along * diameter * (1.25 + 0.5 * phase)).extend(0.0),
                (up * diameter).extend(0.0),
                centre.extend(1.0),
            );
            let envelope = (phase * 3.0).min(1.0).powi(2) * 1.25 * (1.0 - phase).powf(1.2);
            out.push(FlameVolume {
                to_world,
                seed,
                intensity: puff.thickness * envelope,
                appearance: FlameAppearance {
                    density: 1.0,
                    turbulence: 1.1,
                    fireball: None,
                    contact_plane: Default::default(),
                    billow: Some(FlameBillow { origin: ball.nozzle, phase }),
                    ..fire.appearance.clone()
                },
                ..fire.clone()
            });
        }
    }
}

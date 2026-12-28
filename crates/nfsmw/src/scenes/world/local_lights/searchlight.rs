//! The police helicopter's searchlight: an enhanced night light, not something the original has. It only reads the
//! helicopter's pose and what it sees, so the flight, the sight test and the chase are untouched.
//!
//! The beam is held by a hand, not welded to the car: it swings onto the player, stays there with a small sway, and
//! searches around the last known place once the helicopter has lost sight.
use blackbox_gfx::LocalLight;
use glam::{Mat4, Vec3};

/// Where the lamp hangs in the helicopter's frame (metres; x forward, y left, z up): left of the middle, below the nose.
const MOUNT: Vec3 = Vec3::new(1.9, 0.32, 0.42);
/// The light starts this far down the beam, clear of the lamp's own housing.
const CLEAR: f32 = 0.4;
/// The lamp's reach in metres.
const RANGE: f32 = 220.0;
/// Radius of the lit pool where it lands, metres.
const POOL: f32 = 6.0;
/// How fast the beam closes on what it aims at, per second: on the player, and while searching.
const FOLLOW: f32 = 2.6;
const SEARCH: f32 = 1.3;
/// Seconds the lamp takes to come on, and to go out.
const WARM_UP: f32 = 0.7;
const COOL_DOWN: f32 = 1.6;
/// Seconds the pool takes to go as the beam runs onto a tunnel or a roof, and to come back.
const COVER: f32 = 0.2;
const UNCOVER: f32 = 0.35;
/// A target that moves further than this between two frames was placed there: the beam starts over.
const JUMP: f32 = 30.0;
/// The first aim falls this far short of the target, so the beam is seen to swing onto the car.
const SHORT: f32 = 22.0;
/// A cool discharge lamp.
const TINT: Vec3 = Vec3::new(0.88, 0.95, 1.0);

/// What the beam is told each frame, in render space.
#[derive(Debug, Clone, Copy)]
pub(in crate::scenes::world) struct Sight {
    pub pose: Mat4,
    /// The player's car while the helicopter sees it, else the place it was last known.
    pub mark: Vec3,
    pub seen: bool,
    pub leaving: bool,
}

/// The lit lens, for its glow: where it is, the way it points and how bright it is (0 to 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::scenes::world) struct Lens {
    pub at: Vec3,
    pub direction: Vec3,
    pub level: f32,
}

#[derive(Debug, Clone, Copy)]
struct Beam {
    aim: Vec3,
    mark: Vec3,
    seen: bool,
    level: f32,
    /// How much of the light gets through to where it aims: 0 under a roof.
    open: f32,
    /// Seconds since the lamp came on, for the sway and the search pattern.
    age: f32,
    /// Seconds since the player was lost.
    lost: f32,
}

#[derive(Debug, Default)]
pub(in crate::scenes::world) struct Searchlight {
    beam: Option<Beam>,
    lens: Option<Lens>,
    clock: f32,
    covered: bool,
}

impl Searchlight {
    pub fn lens(&self) -> Option<Lens> {
        self.lens
    }

    /// Where the beam aims, in render space, while the lamp burns.
    pub fn aim(&self) -> Option<Vec3> {
        self.beam.map(|beam| beam.aim)
    }

    /// Lets the light through to where the beam aims, or not when that place is `covered`. A light's shadows alone do not
    /// stop it at a tunnel, so the pool would land on a car inside. The lens keeps burning.
    pub fn cover(&mut self, covered: bool) {
        self.covered = covered;
    }

    /// Moves the beam to `clock` (the scene's seconds) and returns its light. `None` without a helicopter, by day
    /// (`strength` 0), or while the lamp points nowhere useful.
    pub fn update(&mut self, sight: Option<Sight>, clock: f32, strength: f32) -> Option<LocalLight> {
        let dt = (clock - self.clock).clamp(0.0, 0.1);
        self.clock = clock;
        self.lens = None;
        let Some(sight) = sight.filter(|_| strength > 0.0) else {
            self.beam = None;
            return None;
        };
        let lamp = sight.pose.transform_point3(MOUNT);
        let beam = self.beam.get_or_insert_with(|| Beam::start(lamp, &sight));
        beam.step(&sight, dt);
        beam.open = match self.covered {
            true => (beam.open - dt / COVER).max(0.0),
            false => (beam.open + dt / UNCOVER).min(1.0),
        };
        let open = beam.open;
        let ray = beam.aim - lamp;
        let distance = ray.length();
        let direction = ray.normalize_or_zero();
        let level = beam.level * downward(direction) * (1.0 - smoothstep(130.0, 180.0, distance));
        if level <= 0.0 {
            return None;
        }
        self.lens = Some(Lens { at: lamp + direction * 0.24, direction, level });
        if open <= 0.0 {
            return None;
        }
        let outer = (POOL / distance.max(1.0)).atan().clamp(0.05, 0.30);
        Some(LocalLight {
            position: (lamp + direction * CLEAR).to_array(),
            direction: direction.to_array(),
            range: RANGE,
            outer_cos: outer.cos(),
            inner_cos: (outer * 0.74).cos(),
            color: (TINT * power(distance) * level * open * strength).to_array(),
            upper_plane: None,
            casts_shadow: true,
            shadow_exclude: None,
        })
    }
}

impl Beam {
    fn start(lamp: Vec3, sight: &Sight) -> Self {
        let back = (lamp - sight.mark).with_z(0.0).normalize_or(Vec3::X);
        Self {
            aim: sight.mark + back * SHORT,
            mark: sight.mark,
            seen: sight.seen,
            level: 0.0,
            open: 1.0,
            age: 0.0,
            lost: 0.0,
        }
    }

    fn step(&mut self, sight: &Sight, dt: f32) {
        self.age += dt;
        self.level = match sight.leaving {
            true => (self.level - dt / COOL_DOWN).max(0.0),
            false => (self.level + dt / WARM_UP).min(1.0),
        };
        // Follow the car's own motion first and close only what is left, so speed alone never pulls the pool off it.
        let moved = sight.mark - self.mark;
        if sight.seen && self.seen {
            self.aim += match moved.length() < JUMP {
                true => moved,
                false => sight.mark - self.aim,
            };
        }
        self.lost = match sight.seen {
            true => 0.0,
            false => self.lost + dt,
        };
        (self.mark, self.seen) = (sight.mark, sight.seen);
        let (goal, rate) = match sight.seen {
            true => (sight.mark + sway(self.age), FOLLOW),
            false => (sight.mark + search(self.lost), SEARCH),
        };
        self.aim += (goal - self.aim) * (1.0 - (-rate * dt).exp());
    }
}

/// The small wander of a hand-held beam that is on its target, metres.
fn sway(t: f32) -> Vec3 {
    Vec3::new((t * 0.9).sin() + 0.5 * (t * 2.3).sin(), (t * 1.13).cos() + 0.5 * (t * 1.9).sin(), 0.0) * 0.55
}

/// The search: widening loops around the last known place, metres.
fn search(t: f32) -> Vec3 {
    let radius = 4.0 + 16.0 * smoothstep(0.0, 9.0, t);
    Vec3::new((t * 0.83).sin(), (t * 0.61).cos(), 0.0) * radius
}

/// The lamp hangs under the helicopter: it fades out before it would point at the horizon.
fn downward(direction: Vec3) -> f32 {
    smoothstep(0.03, 0.14, -direction.z)
}

/// The colour gain that keeps the pool about as bright from any usual height. The renderer's falloff is
/// `reach^2 / (1 + 0.04 d^2)`; past 55 m the pool may dim, which also keeps the haze at the lamp in bounds.
fn power(distance: f32) -> f32 {
    let d = distance.clamp(12.0, 55.0);
    let reach = 1.0 - (d / RANGE).powi(2);
    2.5 * (1.0 + 0.04 * d * d) / (reach * reach)
}

fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
#[path = "searchlight_tests.rs"]
mod tests;

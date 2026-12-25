//! Rain breaking up on a car: drops that splash on the panels facing it, a thin veil just above them, and the water
//! the air tears off the rear edges at speed (`docs/enhanced-wet-surfaces.md`). Everything is kept in the car's frame,
//! so it stays with the body however fast that moves.
mod standing;
mod surface;

use blackbox_gfx::{EffectLayer, EffectVertex};
use glam::{Mat4, Vec3};
use nfsmw_data::car::CarModel;
pub(in crate::scenes::world) use standing::StandingWater;
use surface::Surface;

/// How fast rain falls, in metres per second.
const FALL: f32 = 8.5;
/// Visible splashes per square metre and second in the heaviest rain, on a car that stands still.
const SPLASHES: f32 = 420.0;
/// The most a panel leaning into the wind takes, against one that lies flat.
const MOST_CATCH: f32 = 3.0;
const MAX_SPLASHES: usize = 460;
const MAX_VEILS: usize = 170;
/// Seconds the air takes to bring shed water up to its own speed.
const DRAG_TIME: f32 = 0.1;
/// Seeds from here on are read by `body_rain.wgsl`; the veils' start at the second.
const SPLASH_SEED: f32 = 1000.0;
const VEIL_SEED: f32 = 2000.0;

struct Splash {
    at: Vec3,
    up: Vec3,
    size: f32,
    age: f32,
    life: f32,
    seed: f32,
}

struct Veil {
    from: Vec3,
    /// Speed of the air past the car where this began.
    wind: f32,
    width: f32,
    opacity: f32,
    age: f32,
    life: f32,
    seed: f32,
}

/// What reaches the car in a step.
#[derive(Clone, Copy, Debug)]
pub(in crate::scenes::world) struct RainOnCar {
    /// 0 (dry) to 1 (the heaviest).
    pub rain: f32,
    /// Forward speed in metres per second.
    pub speed: f32,
    /// How open the sky is over the rear, the middle and the front of the car.
    pub open: [f32; 3],
}

pub(in crate::scenes::world) struct BodyRain {
    surface: Option<(u64, Surface)>,
    splashes: Vec<Splash>,
    veils: Vec<Veil>,
    due: [f32; 3],
    random: u32,
    water: StandingWater,
}

impl Default for BodyRain {
    fn default() -> Self {
        Self {
            surface: None,
            splashes: Vec::new(),
            veils: Vec::new(),
            due: [0.0; 3],
            random: 0x9E37_79B9,
            water: StandingWater::default(),
        }
    }
}

impl BodyRain {
    pub fn clear(&mut self) {
        self.splashes.clear();
        self.veils.clear();
        self.water = StandingWater::default();
    }

    /// The water on the panels, for the paint and glass.
    pub fn water(&self) -> StandingWater {
        self.water
    }

    pub fn step(&mut self, model: &CarModel, scale: f32, on: RainOnCar, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.age(dt);
        let rain = on.rain.clamp(0.0, 1.0);
        let open = on.open.iter().sum::<f32>() / 3.0;
        self.water.step(rain * open, on.speed, dt);
        if rain <= 0.0 || open <= 0.0 {
            self.due = [0.0; 3];
            return;
        }
        let key = key(model, scale);
        if self.surface.as_ref().is_none_or(|(built, _)| *built != key) {
            self.surface = Some((key, Surface::of(model, scale)));
        }
        let Some((_, surface)) = self.surface.take() else {
            return;
        };
        self.emit(&surface, RainOnCar { rain, ..on }, dt);
        self.surface = Some((key, surface));
    }

    fn age(&mut self, dt: f32) {
        self.splashes.retain_mut(|splash| {
            splash.age += dt;
            splash.age < splash.life
        });
        self.veils.retain_mut(|veil| {
            veil.age += dt;
            veil.age < veil.life
        });
    }

    fn emit(&mut self, surface: &Surface, on: RainOnCar, dt: f32) {
        if surface.top.is_empty() {
            return;
        }
        let wind = on.speed.max(0.0);
        let hurry = (wind / 40.0).min(1.0);
        // Light rain is fewer drops, not fainter ones.
        for _ in 0..self.take_due(0, SPLASHES * on.rain * surface.area() * MOST_CATCH, dt) {
            let point = surface.top[self.pick(surface.top.len())];
            let caught = catch(point.normal, on.speed);
            if self.random() * MOST_CATCH > caught || !self.reaches(point.at, &on) {
                continue;
            }
            if self.splashes.len() >= MAX_SPLASHES {
                break;
            }
            let life = (0.075 + 0.06 * self.random()) * (1.0 - 0.35 * hurry);
            // Mostly small drops, now and then a fat one.
            let fat = self.random();
            let splash = Splash {
                at: point.at,
                // The wind lays the crown over.
                up: (point.normal - Vec3::X * 1.6 * hurry).normalize_or(Vec3::Z),
                size: (0.013 + 0.024 * fat * fat * fat) * (1.0 + 0.4 * hurry),
                // It landed at some moment of this step, so that long steps do not make them all the same age.
                age: self.random() * dt.min(life * 0.9),
                life,
                seed: SPLASH_SEED + 900.0 * self.random(),
            };
            self.splashes.push(splash);
        }
        // Fine water hangs over the panels in heavy rain, and the wind draws it out into threads.
        for _ in 0..self.take_due(1, 260.0 * on.rain * on.rain, dt) {
            let point = surface.top[self.pick(surface.top.len())];
            if catch(point.normal, on.speed) > 0.3 && self.reaches(point.at, &on) {
                self.veil(point.at + point.normal * 0.03, wind * 0.35, 0.26, 0.20);
            }
        }
        if surface.edges.is_empty() {
            return;
        }
        let shed = ((wind - 8.0) / 27.0).clamp(0.0, 1.0) * on.rain.sqrt();
        for _ in 0..self.take_due(2, 300.0 * shed, dt) {
            let edge = surface.edges[self.pick(surface.edges.len())];
            if self.reaches(edge, &on) {
                self.veil(edge, wind, 0.30 + 0.30 * shed, 0.20);
            }
        }
    }

    fn veil(&mut self, from: Vec3, wind: f32, opacity: f32, width: f32) {
        if self.veils.len() >= MAX_VEILS {
            return;
        }
        let veil = Veil {
            from,
            wind,
            opacity,
            width: width * (0.7 + 0.6 * self.random()),
            age: 0.05 * self.random(),
            life: 0.2 + 0.1 * self.random(),
            seed: VEIL_SEED + 400.0 * self.random(),
        };
        self.veils.push(veil);
    }

    /// Whether the sky over `at` is open, by chance where a roof's edge crosses the car.
    fn reaches(&mut self, at: Vec3, on: &RainOnCar) -> bool {
        let along = (at.x / 1.6).clamp(-1.0, 1.0);
        let end = if along < 0.0 { on.open[0] } else { on.open[2] };
        let open = on.open[1] + (end - on.open[1]) * along.abs();
        self.random() < open
    }

    /// How many of a thing that comes `rate` times a second start in this step.
    fn take_due(&mut self, which: usize, rate: f32, dt: f32) -> usize {
        // A stall owes no burst.
        let due = self.due[which] + rate * dt.min(0.05);
        self.due[which] = due.fract();
        due as usize
    }

    fn pick(&mut self, of: usize) -> usize {
        ((self.random() * of as f32) as usize).min(of - 1)
    }

    fn random(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / (1u32 << 24) as f32
    }

    /// The quads of a car at `car`, seen from `camera`. `light` gives the light on water at a place in the car's frame
    /// and in the world.
    pub fn draw(&self, car: Mat4, camera: Vec3, light: impl Fn(Vec3, Vec3) -> Vec3, out: &mut Vec<EffectVertex>) {
        for splash in &self.splashes {
            let at = car.transform_point3(splash.at);
            let up = car.transform_vector3(splash.up);
            quad(
                out,
                at + up * splash.size * 0.86,
                up * splash.size,
                splash.size,
                camera,
                Shade { colour: light(splash.at, at), opacity: 0.90, detail: [splash.age / splash.life, -splash.seed] },
            );
        }
        for veil in &self.veils {
            let gone = 1.0 - (-veil.age / DRAG_TIME).exp();
            let back = veil.wind * (veil.age - DRAG_TIME * gone);
            let local = veil.from + Vec3::new(-back, 0.0, 0.10 * veil.age);
            let at = car.transform_point3(local);
            let t = veil.age / veil.life;
            let long = 0.10 + 0.02 * veil.wind * gone;
            let near = ((at.distance(camera) - 1.0) / 2.0).clamp(0.0, 1.0);
            let opacity = veil.opacity * (t * 8.0).min(1.0) * (1.0 - t) * near;
            let along = car.transform_vector3(Vec3::NEG_X) * long;
            quad(
                out,
                at,
                along,
                veil.width * (1.0 + t),
                camera,
                Shade { colour: light(local, at), opacity, detail: [t, -veil.seed] },
            );
        }
    }
}

struct Shade {
    colour: Vec3,
    opacity: f32,
    detail: [f32; 2],
}

/// A quad around `at` that keeps the axis `up` and turns its face to the camera; its uv runs from -1 to 1.
fn quad(out: &mut Vec<EffectVertex>, at: Vec3, up: Vec3, half_width: f32, camera: Vec3, shade: Shade) {
    let Some(across) = up.cross(camera - at).try_normalize() else {
        return;
    };
    let across = across * half_width;
    let colour = shade.colour.clamp(Vec3::ZERO, Vec3::ONE).extend(shade.opacity.clamp(0.0, 1.0));
    let colour = (colour * 255.0).to_array().map(|channel| channel as u8);
    let corners = [at - across - up, at + across - up, at + across + up, at - across + up];
    EffectLayer::particle_quad_uv(out, corners, colour, shade.detail, [[-1.0; 2], [1.0; 2]]);
}

/// The rain a panel takes at `speed`, against the same panel on a car that stands still.
fn catch(normal: Vec3, speed: f32) -> f32 {
    (1.0 + speed * normal.x / (FALL * normal.z.max(0.12))).clamp(0.0, MOST_CATCH)
}

/// Tells one assembled car from another; parts and scale change its shape, paint does not.
fn key(model: &CarModel, scale: f32) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    model.name.hash(&mut hasher);
    scale.to_bits().hash(&mut hasher);
    for placement in &model.placements {
        (placement.solid, placement.slot).hash(&mut hasher);
    }
    hasher.finish()
}

#[cfg(test)]
mod tests;

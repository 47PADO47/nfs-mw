//! Impulse-driven contact effects. All particle state is in render space (metres, Z up).
mod draw;
pub(in crate::scenes::world) use draw::SequenceView;
mod lighting;
mod response;
use super::{Kind, RawContact, space};
use crate::scenes::world::vehicle_effects::sweep;
use crate::settings::SparkTuning;
use blackbox_attrib::vlt_hash;
use glam::Vec3;

const LIMIT: usize = 512;
const RANGE: f32 = 65.0;

pub(super) fn handles(c: RawContact) -> bool {
    if c.kind == Kind::Object {
        return true;
    }
    if c.kind == Kind::World {
        return !c.bottom && c.normal.y.abs() < 0.65;
    }
    // Chassis impacts only. Wheel contact alone must never start a shower.
    c.kind == Kind::Ground
        && c.normal.y > 0.72
        && c.delta_v >= 0.65
        && c.closing.length_squared() >= 2.2 * 2.2
        && c.sliding.length_squared() > 100.0
        && ["asphalt", "concrete", "stone", "metal"].iter().any(|name| c.surface == vlt_hash(name))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Surface {
    Metal,
    Masonry,
    Wood,
    Plastic,
    Glass,
    Soft,
    Mixed,
}
impl Surface {
    fn of(hash: u32) -> Self {
        if hash == vlt_hash("metal") {
            return Self::Metal;
        }
        if hash == vlt_hash("wood") {
            return Self::Wood;
        }
        if hash == vlt_hash("concrete") || hash == vlt_hash("stone") {
            return Self::Masonry;
        }
        if hash == vlt_hash("plastic") {
            return Self::Plastic;
        }
        if hash == vlt_hash("glass") {
            return Self::Glass;
        }
        if ["particulate", "organic", "liquid", "softbarrier", "rubber"].iter().any(|name| hash == vlt_hash(name)) {
            return Self::Soft;
        }
        Self::Mixed
    }
}

#[derive(Clone, Copy)]
struct Patch {
    point: Vec3,
    normal: Vec3,
    tangent: Vec3,
    impulse: f32,
    closing: f32,
    surface: Surface,
    density: f32,
    carry: Vec3,
}

#[derive(Default)]
struct ContactState {
    owner: u64,
    patch: Option<Patch>,
    idle: f32,
    cooldown: f32,
    load: f32,
    credit: f32,
    travel: f32,
    last: Option<Patch>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KindFx {
    Hot,
    Dust,
    Chip,
    Plastic,
    Glass,
    Flash,
}

struct Particle {
    kind: KindFx,
    pos: Vec3,
    prev: Vec3,
    vel: Vec3,
    drag: f32,
    radius: f32,
    age: f32,
    life: f32,
    bounced: bool,
    seed: f32,
}

#[derive(Default)]
pub(in crate::scenes::world) struct WallFx {
    pub(in crate::scenes::world) tuning: SparkTuning,
    contacts: Vec<ContactState>,
    particles: Vec<Particle>,
    rng: u32,
    emitted: u64,
    last: Option<Surface>,
    pairs: Vec<response::Pair>,
    surfaces: std::collections::HashMap<u32, Surface>,
    lights: Vec<lighting::Pulse>,
}

impl WallFx {
    #[cfg(test)]
    pub(in crate::scenes::world) fn live_sparks(&self) -> usize {
        self.particles.iter().filter(|p| p.kind == KindFx::Hot && p.age < p.life).count()
    }

    pub(super) fn status(&self) -> String {
        if self.emitted == 0 {
            return String::new();
        }
        let hot = self.particles.iter().filter(|p| p.kind == KindFx::Hot).count();
        format!(
            "; enhanced wall: {} live, {} emitted, {} hot, last {:?}",
            self.particles.len(),
            self.emitted,
            hot,
            self.last
        )
    }

    pub(super) fn begin(&mut self, dt: f32) {
        self.age_lights(dt);
        self.pairs.clear();
        self.contacts.retain_mut(|source| {
            source.idle += dt;
            source.cooldown = (source.cooldown - dt).max(0.0);
            source.load *= (-dt * 22.0).exp();
            source.patch = None;
            source.idle < 0.24
        });
        self.particles.retain_mut(|p| {
            p.age += dt;
            if p.age >= p.life {
                return false;
            }
            p.prev = p.pos;
            let gravity = match p.kind {
                KindFx::Dust => -0.65,
                KindFx::Flash => 0.0,
                _ => 9.81,
            };
            let decay = (-dt * p.drag).exp();
            let next = p.vel * decay - Vec3::Z * gravity * ((1.0 - decay) / p.drag);
            p.pos += (p.vel + next) * (0.5 * dt);
            p.vel = next;
            true
        });
    }

    #[cfg(test)]
    fn offer(&mut self, owner: u64, c: RawContact, camera: Vec3) {
        self.offer_material(owner, c, camera, Surface::of(c.surface), Vec3::ZERO);
    }

    /// One dominant contact per owner per tick, independent of how many probes overlap a seam.
    fn offer_material(&mut self, owner: u64, c: RawContact, camera: Vec3, surface: Surface, carry: Vec3) {
        let point = space::to_render(c.point.to_array());
        if !c.delta_v.is_finite() || c.delta_v <= 0.0 || point.distance_squared(camera) > RANGE * RANGE {
            return;
        }
        let index = match self.contacts.iter().position(|s| s.owner == owner) {
            Some(i) => i,
            None if self.contacts.len() < 32 => {
                self.contacts.push(ContactState { owner, ..Default::default() });
                self.contacts.len() - 1
            }
            None => return,
        };
        let s = &mut self.contacts[index];
        if s.patch.is_some_and(|p| p.impulse >= c.delta_v) {
            return;
        }
        s.patch = Some(Patch {
            point,
            normal: space::to_render(c.normal.to_array()).normalize_or_zero(),
            tangent: space::to_render(c.sliding.to_array()).clamp_length_max(90.0),
            closing: c.closing.length(),
            impulse: c.delta_v,
            surface,
            carry,
            density: (1.0 - (point.distance(camera) - 16.0) / 52.0).clamp(0.18, 1.0),
        });
    }

    pub(super) fn finish(&mut self, dt: f32) {
        self.finish_pairs();
        for s in &mut self.contacts {
            let Some(patch) = s.patch.take() else { continue };
            let speed = patch.tangent.length();
            let sweep = patch.sweep(s.last.filter(|_| s.idle <= dt * 1.5), dt);
            s.last = Some(patch);
            let slip = ((speed - 3.5) / 27.0).clamp(0.0, 1.35);
            let impact = ((patch.closing.min(patch.impulse * 3.0) - 1.4) / 10.0).clamp(0.0, 1.0);
            let strike = impact > 0.0 && s.cooldown == 0.0 && self.tuning.impact > 0;
            if s.idle > 0.075 {
                s.credit = 0.0;
            }
            s.idle = 0.0;
            // Impulse divided by mass already integrates over time. Smooth the load, not the birth count.
            s.load = (s.load + patch.impulse * 2.7).min(1.0);
            let strength = slip * s.load.sqrt();
            let scale = match patch.surface {
                Surface::Metal => 1.15,
                Surface::Masonry => 0.78,
                Surface::Wood | Surface::Plastic => 0.53,
                Surface::Glass => 0.92,
                Surface::Soft => 0.14,
                Surface::Mixed => 0.95,
            };
            // Fewer slivers for distant traffic. Wood chips keep their original count.
            let grains = match patch.surface {
                Surface::Wood | Surface::Plastic | Surface::Soft | Surface::Glass => 1.0,
                _ => patch.density * (3.25 + 2.25 * strength.min(1.0)),
            };
            let mut burst = 0;
            if strike {
                burst = ((4.0 + 15.0 * impact.sqrt()) * scale * grains * SparkTuning::scale(self.tuning.impact)).round()
                    as usize;
                s.cooldown = 0.18;
            }
            // Integrate over travelled metres rather than polling random noise per frame.
            let roughness = |x: f32| x - 0.064 * (x * 6.7).cos() - 0.016 * (x * 19.3).cos();
            let end = s.travel + speed * dt;
            let pulse = (roughness(end) - roughness(s.travel)) / (speed * dt).max(0.0001);
            s.travel = end;
            s.credit += SparkTuning::scale(self.tuning.scrape)
                * pulse
                * grains
                * scale
                * slip
                * (dt.min(0.034) * (12.0 + 63.0 * s.load.sqrt()) + 3.8 * patch.impulse.min(0.45));
            let amount = s.credit.floor();
            s.credit -= amount;
            let count = (amount as usize + burst).min(132).min(LIMIT - self.particles.len());
            if count == 0 {
                continue;
            }
            let energy = strength.max(impact).clamp(0.05, 1.0);
            for j in 0..count {
                let particle = spawn(&mut self.rng, patch, energy, j < burst, sweep);
                self.particles.push(particle);
            }
            self.last = Some(patch.surface);
            self.emitted += count as u64;
            if !matches!(patch.surface, Surface::Metal | Surface::Masonry | Surface::Mixed) {
                continue;
            }
            if strike || strength > 0.24 {
                lighting::pulse(&mut self.lights, s.owner, patch, energy, strike);
            }
            if strike && self.particles.len() < LIMIT {
                self.particles.push(Particle {
                    kind: KindFx::Flash,
                    pos: patch.point + patch.normal * 0.048,
                    prev: patch.point,
                    vel: patch.carry + patch.tangent * 0.25,
                    drag: 12.0,
                    radius: 0.18 + 0.29 * energy,
                    age: 0.0,
                    life: 0.057,
                    bounced: false,
                    seed: if patch.surface == Surface::Metal { energy } else { 0.0 },
                });
            }
        }
    }

    /// The opening holds on the flying fragments after the cars separate.
    pub(in crate::scenes::world) fn finish_opening_step(&mut self, world: &blackbox_collision::CollisionWorld) {
        // begin aged the old grains. Only this tick's births are at the end with zero age.
        for p in self.particles.iter_mut().rev().take_while(|p| p.age == 0.0) {
            if p.kind == KindFx::Hot {
                p.life += 0.45 * p.seed.powi(4);
            }
        }
        self.bounce(world);
    }

    pub(in crate::scenes::world) fn bounce(&mut self, world: &blackbox_collision::CollisionWorld) {
        let mut children = [None, None, None, None, None, None, None, None];
        let room = (LIMIT - self.particles.len()).min(children.len());
        let mut count = 0;
        for p in &mut self.particles {
            if p.age == 0.0 || matches!(p.kind, KindFx::Flash | KindFx::Dust) {
                continue;
            }
            let Some(hit) =
                sweep::world_hit(world, Vec3::from(space::to_physics(p.prev)), Vec3::from(space::to_physics(p.pos)))
            else {
                continue;
            };
            let normal = space::to_render(hit.normal).normalize_or_zero();
            let speed = p.vel.dot(normal);
            if speed >= 0.0 {
                continue;
            }
            p.pos = space::to_render(hit.point) + normal * 0.012;
            p.prev = p.pos;
            if p.bounced {
                p.life = p.age;
                continue;
            }
            p.vel = (p.vel - normal * speed) * 0.63 - normal * speed * 0.36;
            p.life = p.age + (p.life - p.age) * 0.58;
            p.bounced = true;
            if count < room
                && let Some(chip) = p.split(normal, -speed)
            {
                children[count] = Some(chip);
                count += 1;
            }
        }
        self.particles.extend(children.into_iter().flatten());
        self.emitted += count as u64;
    }
}

fn spawn(state: &mut u32, patch: Patch, energy: f32, burst: bool, sweep: Vec3) -> Particle {
    let mut random = || {
        *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (*state >> 8) as f32 / 16_777_216.0
    };
    let roll = random();
    let ground = patch.normal.z > 0.72;
    let kind = match patch.surface {
        Surface::Soft => KindFx::Dust,
        Surface::Plastic => KindFx::Plastic,
        Surface::Glass => KindFx::Glass,
        Surface::Wood if roll < 0.76 => KindFx::Chip,
        Surface::Wood => KindFx::Dust,
        Surface::Masonry if roll < 0.057 => KindFx::Dust,
        Surface::Mixed if roll < 0.026 && !ground => KindFx::Dust,
        _ => KindFx::Hot,
    };
    let seed = random();
    let along = patch.tangent.normalize_or(patch.normal.cross(Vec3::Z).normalize_or(Vec3::X));
    let side = patch.normal.cross(along).normalize_or_zero();
    let up = match ground {
        true => patch.normal,
        false => (Vec3::Z - patch.normal * patch.normal.z).normalize_or_zero(),
    };
    let impulse = match burst {
        true => 1.0 + energy * 1.35,
        false => 0.62 + energy * 0.68,
    };
    let (radius, life, drag) = match kind {
        KindFx::Dust => (0.12 + random() * 0.16, 0.22 + random() * 0.22, 7.0),
        KindFx::Glass => (0.008 + random() * 0.022, 0.29 + random() * 0.28, 2.5),
        KindFx::Plastic => (0.014 + random() * 0.022, 0.23 + random() * 0.23, 3.2),
        KindFx::Chip => (0.012 + random() * 0.016, 0.18 + random() * 0.18, 3.8),
        _ => {
            // A few heavier fragments stay hot longer than the fine spray.
            let mass = seed.powi(4);
            (
                0.0030 + 0.0065 * mass + 0.0016 * random(),
                0.115 + 0.105 * random() + 0.14 * mass,
                2.4 + 5.0 * (1.0 - seed),
            )
        }
    };
    let speed = patch.tangent.length();
    // Distribute births along the distance travelled during this solver tick.
    let gap = if burst { Vec3::ZERO } else { sweep * random() };
    let pos = patch.point + patch.normal * (0.018 + random() * 0.035) - gap + side * (random() - 0.5) * 0.084;
    let vel = match kind {
        KindFx::Dust => patch.tangent * (0.09 + 0.15 * random()) + patch.normal * random() * 1.7 + up * random(),
        KindFx::Chip | KindFx::Glass | KindFx::Plastic => {
            patch.tangent * (0.18 + 0.4 * random())
                + patch.normal * (0.6 + random() * 2.9)
                + up * (random() * 3.7 - 0.8) * impulse
        }
        _ => {
            // Most grains slide along the face and drop past the rear tire. Ricochets
            // break away from that sheet at wider angles.
            let skim = random() < 0.72;
            let lift = match skim {
                true => (random() * 2.85 - 1.4) * impulse,
                false => (random() * 5.2 - 1.2) * impulse,
            };
            let travel = match (skim, speed < 4.0) {
                (_, true) => (random() - 0.5) * impulse * 8.0,
                (true, false) => -(0.12 + random() * 0.37) * speed.min(40.0) - random() * impulse * 2.5,
                (false, false) => speed * (random() * 0.77 - 0.22),
            };
            match ground {
                true => {
                    along * travel + side * (random() - 0.5) * (5.0 + 3.8 * impulse) + up * (0.25 + lift.abs() * 0.69)
                }
                false => {
                    let away = match skim {
                        true => 0.13 + random().powi(2) * 1.65,
                        false => random() * 2.6 * impulse,
                    };
                    along * travel + patch.normal * away + up * lift
                }
            }
        }
    };
    let vel = vel + patch.carry * 0.78;
    Particle { kind, pos, prev: pos, vel, drag, radius, age: 0.0, life, bounced: false, seed }
}

impl Particle {
    fn split(&self, normal: Vec3, speed: f32) -> Option<Self> {
        if self.kind != KindFx::Hot || self.seed < 0.73 || speed < 2.8 || self.age > self.life * 0.78 {
            return None;
        }
        let side = normal.cross(self.vel).normalize_or_zero() * (self.seed * 7.0 - 4.1);
        Some(Self {
            kind: KindFx::Hot,
            pos: self.pos,
            prev: self.pos,
            vel: self.vel * 0.58 + side + normal * 0.6,
            drag: 9.0,
            radius: self.radius * 0.46,
            age: 0.034,
            life: 0.086 + 0.03 * self.seed,
            bounced: true,
            seed: 1.0 - self.seed,
        })
    }
}

#[cfg(test)]
mod gpu;
#[cfg(test)]
mod tests;

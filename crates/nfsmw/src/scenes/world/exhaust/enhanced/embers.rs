//! Small, staggered sprays. Each spray retains its launch frame, independent
//! of the life of the luminous jet and of later steering and shifts.
use blackbox_collision::CollisionWorld;
use blackbox_gfx::EffectLayer;
use glam::{Mat4, Vec3};

use super::{Enhanced, burst::random, contact::cast};
use crate::garage::BackfireEvent;
use crate::scenes::world::exhaust::CarState;
use crate::scenes::world::vehicle_effects::geometry::{glow, streak};
use crate::settings::BackfireStyle;

const MAX_AGE: f32 = 0.26;
const MAX_SPRAYS: usize = 5;

#[derive(Default)]
pub(super) struct Sprays {
    live: Vec<Source>,
    serial: u32,
}

struct Source {
    pose: Mat4,
    velocity: Vec3,
    seed: u32,
    count: u32,
    /// Launch speed, relative to a backfire's.
    vigour: f32,
    brightness: f32,
    age: f32,
    presented: bool,
    /// Gas shed by a sustained jet catches the air and takes the scene's motion blur.
    drifting: bool,
}

impl Sprays {
    pub fn clear(&mut self) {
        self.live.clear();
    }

    pub fn trigger(&mut self, kind: BackfireEvent, style: &BackfireStyle, car: &CarState, load: f32) {
        if style.size == 0 || style.duration == 0 || style.variation == 0 || style.brightness == 0 || load < 0.65 {
            return;
        }
        self.serial = self.serial.wrapping_add(1);
        let seed = self.serial.wrapping_mul(0x9e37_79b9);
        let (chance, min, extra) = match kind {
            BackfireEvent::Shift => (0.78, 8, 5.0),
            BackfireEvent::Pop => (0.52, 5, 4.0),
        };
        if random(seed ^ 7) >= chance * load.min(1.0) {
            return;
        }
        self.push(Source {
            pose: car.to_world,
            velocity: car.velocity,
            seed,
            count: min + (extra * random(seed ^ 29)) as u32,
            vigour: 1.0,
            brightness: f32::from(style.brightness) / 100.0,
            age: 0.0,
            presented: false,
            drifting: false,
        });
    }

    /// Sparks from the nitrous flame itself, thrown by the car as it is drawn.
    pub fn throw(&mut self, pose: Mat4, velocity: Vec3, count: u32) {
        if count == 0 {
            return;
        }
        self.serial = self.serial.wrapping_add(1);
        let seed = self.serial.wrapping_mul(0x9e37_79b9);
        self.push(Source {
            pose,
            velocity,
            seed,
            count,
            vigour: 1.7,
            brightness: 1.3,
            age: 0.0,
            presented: true,
            drifting: true,
        });
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.live.is_empty()
    }

    fn push(&mut self, source: Source) {
        if self.live.len() == MAX_SPRAYS {
            self.live.remove(0);
        }
        self.live.push(source);
    }

    pub fn step(&mut self, dt: f32) {
        // Until first presentation, count only the physics ticks after ignition.
        for source in &mut self.live {
            if !source.presented {
                source.age += dt;
            }
        }
        self.live.retain(|source| source.age < MAX_AGE);
    }

    pub fn present(&mut self, dt: f32, pose: Mat4) {
        for source in &mut self.live {
            if source.presented {
                source.age += dt;
                continue;
            }
            // Bind once to the interpolated car, not the next physics pose.
            // A whole tick of separation is a metre at highway speeds.
            let delta = pose.w_axis.truncate() - source.pose.w_axis.truncate() - source.velocity * source.age;
            if delta.length_squared() < 4.0 {
                source.pose.w_axis += delta.extend(0.0);
            }
            source.presented = true;
        }
        self.live.retain(|source| source.age < MAX_AGE);
    }
}

struct Ember {
    start: Vec3,
    inherited: Vec3,
    launch: Vec3,
    drag: f32,
    slip: f32,
    age: f32,
    life: f32,
}

impl Ember {
    fn sample(source: &Source, pipes: &[Mat4], index: u32, offset: Vec3) -> Option<Self> {
        let key = source.seed.wrapping_add(index * 7919);
        let delay = 0.048 * (index as f32 + 0.65 * random(key ^ 9)) / source.count as f32;
        let age = source.age - delay;
        let life = 0.118 + 0.086 * random(key ^ 11);
        if !(0.0..life).contains(&age) {
            return None;
        }
        let pipe = source.pose * pipes[(source.seed.wrapping_add(index)) as usize % pipes.len()];
        let start = pipe.w_axis.truncate() + offset + source.velocity * delay;
        let angle = random(key ^ 1) * std::f32::consts::TAU;
        let spread = 0.15 + random(key ^ 3) * 0.29;
        let cone = Vec3::new(angle.cos() * spread, angle.sin() * spread, 1.0);
        let launch = pipe.transform_vector3(cone).normalize_or_zero() * (4.4 + 4.1 * random(key ^ 5)) * source.vigour
            + Vec3::Z * 0.48;
        Some(Self {
            start,
            inherited: source.velocity,
            launch,
            drag: 3.2 + 2.4 * random(key ^ 23),
            slip: 0.075 + 0.12 * random(key ^ 31),
            age,
            life,
        })
    }

    fn at(&self, t: f32) -> Vec3 {
        // Air in the near wake is moving with the car. Apply drag to the
        // speed relative to that air, leaving a smooth, curved trajectory.
        let travel = -(-self.drag * t).exp_m1() / self.drag;
        let forward = t - self.slip * (t - travel);
        let drop = 9.81 * (t - travel) / self.drag;
        self.start + self.inherited * forward + self.launch * travel - Vec3::Z * drop
    }

    fn draw(&self, world: &CollisionWorld, camera: Vec3, forward: Vec3, brightness: f32, layer: &mut EffectLayer) {
        let head = self.at(self.age);
        if head.distance_squared(camera) > 40.0 * 40.0
            || self.start.distance_squared(head) < 1e-6
            || cast(world, self.start, head).is_some()
        {
            return;
        }
        let shutter = self.age.min(0.009);
        let tail = self.at(self.age - shutter) + self.inherited * shutter;
        let heat = 1.0 - self.age / self.life;
        let fade = (self.age / 0.008).min(1.0) * (heat * 1.65).min(1.0);
        let alpha = (255.0 * fade * brightness).min(255.0);
        let colour = [255, (42.0 + 181.0 * heat) as u8, (135.0 * heat * heat) as u8, alpha as u8];
        let first = layer.streaks.len();
        streak(&mut layer.streaks, head, tail, 0.004 + 0.006 * heat, colour, camera, forward);
        // Preserve the warm core in sunlight without enlarging the halo.
        for vertex in &mut layer.streaks[first..] {
            vertex.detail[0] = 1.0 + 1.4 * heat;
        }
        glow(&mut layer.glows, head, 0.010 + 0.009 * heat, colour, camera, forward);
    }
}

impl Enhanced {
    pub fn embers(&self, pipes: &[Mat4], world: &CollisionWorld, camera: Vec3, forward: Vec3, layer: &mut EffectLayer) {
        if !self.enabled
            || self.distant
            || self.texture.is_none()
            || self.preview.is_some()
            || self.burst_preview.is_some()
            || pipes.is_empty()
        {
            return;
        }
        // Fixed-camera captures rebase the displayed car after stepping it.
        let offset = self.visual_position.map_or(Vec3::ZERO, |p| self.pose.w_axis.truncate() - p);
        for source in &self.sparks.live {
            let start = layer.streaks.len();
            for index in 0..source.count {
                if let Some(ember) = Ember::sample(source, pipes, index, offset) {
                    ember.draw(world, camera, forward, source.brightness, layer);
                }
            }
            if source.drifting && layer.streaks.len() > start {
                layer.drifting_streaks.push(start..layer.streaks.len());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car() -> CarState {
        CarState {
            to_world: Mat4::IDENTITY,
            velocity: Vec3::X * 60.0,
            gear: 3,
            throttle: 1.0,
            exhaust_load: 1.0,
            nitrous: false,
            bottle: 1.0,
        }
    }

    fn emit(sprays: &mut Sprays, car: &CarState) {
        sprays.trigger(BackfireEvent::Shift, &BackfireStyle::default(), car, car.exhaust_load);
    }

    #[test]
    fn highway_wake_sheds_speed_progressively_and_keeps_staggered_emitters_close() {
        let car = car();
        let mut sprays = Sprays::default();
        emit(&mut sprays, &car);
        let back = Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2);
        sprays.step(0.10);
        let source = &sprays.live[0];
        for i in 0..source.count {
            let spark = Ember::sample(source, &[back], i, Vec3::ZERO).unwrap();
            let behind = car.velocity * source.age - spark.at(spark.age);
            assert!((0.15..1.1).contains(&behind.x), "unphysical gap {behind:?}");
            let lag = |t| (spark.start + car.velocity * t - spark.at(t)).x;
            assert!(lag(0.02) > 0.0 && lag(0.08) > lag(0.02));
        }
    }

    #[test]
    fn first_frame_uses_the_rendered_car_then_flight_ignores_new_steering() {
        let car = car();
        let mut sprays = Sprays::default();
        emit(&mut sprays, &car);
        sprays.step(0.012);
        let anchor = Mat4::from_translation(Vec3::X * 0.22);
        sprays.present(0.050, anchor);
        let source = &sprays.live[0];
        let resolved = source.pose.w_axis.truncate() + source.velocity * source.age;
        assert!(resolved.abs_diff_eq(anchor.w_axis.truncate(), 1e-5));
        let launch = source.pose;
        sprays.present(0.010, Mat4::from_rotation_z(1.0));
        assert_eq!(sprays.live[0].pose, launch);
        assert!((sprays.live[0].age - 0.022).abs() < 1e-6);
    }

    #[test]
    fn flight_is_independent_of_tick_grouping_and_has_a_hard_limit() {
        let car = car();
        let position = |frames| {
            let mut sprays = Sprays::default();
            emit(&mut sprays, &car);
            sprays.present(0.0, car.to_world);
            for _ in 0..frames {
                sprays.step(0.1 / frames as f32);
                sprays.present(0.1 / frames as f32, car.to_world);
            }
            let ember = Ember::sample(&sprays.live[0], &[Mat4::IDENTITY], 0, Vec3::ZERO).unwrap();
            ember.at(ember.age)
        };
        assert!(position(3).abs_diff_eq(position(6), 1e-5));
        assert!(position(6).abs_diff_eq(position(14), 1e-5));
        let mut sprays = Sprays::default();
        for _ in 0..50 {
            emit(&mut sprays, &car);
        }
        assert_eq!(sprays.live.len(), MAX_SPRAYS);
        sprays.step(MAX_AGE);
        assert!(sprays.live.is_empty());
    }
}

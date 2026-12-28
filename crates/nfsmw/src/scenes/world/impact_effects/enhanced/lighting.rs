//! A short-lived pool of light at the hottest contact. No extra shadow maps.
use super::{Patch, Surface, WallFx};
use blackbox_gfx::LocalLight;
use glam::Vec3;

pub(super) struct Pulse {
    owner: u64,
    point: Vec3,
    normal: Vec3,
    energy: f32,
    age: f32,
}

pub(super) fn pulse(lights: &mut Vec<Pulse>, owner: u64, patch: Patch, energy: f32, strike: bool) {
    let gain = match patch.surface {
        Surface::Metal => 1.0,
        Surface::Masonry => 0.53,
        _ => 0.76,
    };
    let intensity = energy * gain * if strike { 1.0 } else { 0.35 };
    let next = Pulse { owner, point: patch.point, normal: patch.normal, energy: intensity, age: 0.0 };
    if let Some(old) = lights.iter_mut().find(|p| p.owner == owner) {
        if old.point.distance_squared(next.point) < 0.8 && old.power() > intensity {
            return;
        }
        *old = next;
        return;
    }
    if lights.len() < 32 {
        lights.push(next);
    }
}

impl Pulse {
    fn power(&self) -> f32 {
        self.energy * (1.0 - self.age / 0.098).max(0.0).powi(2)
    }
    fn light(&self, facing: f32) -> LocalLight {
        let power = self.power();
        let normal = self.normal;
        let axis = match normal.z.abs() > 0.78 {
            true => normal * facing,
            false => (normal * facing - Vec3::Z * 0.68).normalize_or_zero(),
        };
        LocalLight {
            position: (self.point + normal * 0.105 + Vec3::Z * 0.075).to_array(),
            range: 0.68 + 1.12 * power.sqrt(),
            color: (Vec3::new(1.0, 0.42 + 0.21 * power, 0.12 + 0.16 * power) * power * 1.65).to_array(),
            direction: axis.to_array(),
            outer_cos: 0.065,
            inner_cos: 0.65,
            casts_shadow: false,
            upper_plane: None,
            shadow_exclude: None,
        }
    }
}

impl WallFx {
    pub(super) fn age_lights(&mut self, dt: f32) {
        self.lights.retain_mut(|p| {
            p.age += dt;
            p.power() > 0.012
        });
    }
    pub(in crate::scenes::world) fn spill(&self, camera: Vec3) -> Option<[LocalLight; 2]> {
        let score = |p: &Pulse| p.power() / (4.0 + camera.distance_squared(p.point));
        let p = self
            .lights
            .iter()
            .filter(|p| p.power() > 0.012 && p.point.distance_squared(camera) < 24.0 * 24.0)
            .max_by(|a, b| score(a).total_cmp(&score(b)))?;
        let gain = super::SparkTuning::scale(self.tuning.light);
        if gain == 0.0 {
            return None;
        }
        Some([p.light(-1.0), p.light(1.0)].map(|mut l| {
            l.color = l.color.map(|c| c * gain);
            l
        }))
    }
}

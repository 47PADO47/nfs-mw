use super::{KindFx, Particle, WallFx};
use crate::scenes::world::vehicle_effects::geometry;
use blackbox_gfx::EffectLayer;
use glam::Vec3;

impl WallFx {
    pub(in crate::scenes::world) fn draw(&self, camera: Vec3, forward: Vec3, motion: Vec3, layer: &mut EffectLayer) {
        for p in &self.particles {
            let view = p.pos - camera;
            let depth = view.dot(forward);
            if depth < 0.24 || p.age >= p.life {
                continue;
            }
            let age = p.age / p.life;
            let fade = ((depth - 0.24) / 1.35).min(1.0) * ((super::RANGE - depth) / 18.0).clamp(0.0, 1.0);
            let mut weight = fade * (1.0 - age * age);
            if matches!(p.kind, KindFx::Hot | KindFx::Flash) {
                weight *= super::SparkTuning::scale(self.tuning.brightness);
                if weight == 0.0 {
                    continue;
                }
            }
            match p.kind {
                KindFx::Hot => {
                    p.shaving(camera, forward, layer, weight, age, (p.vel - motion) * self.tuning.length_scale())
                }
                KindFx::Flash => {
                    if p.seed > 0.52 && age < 0.54 {
                        let core = weight * p.seed * (1.0 - age / 0.54);
                        geometry::glow(
                            &mut layer.glows,
                            p.pos,
                            p.radius * 0.39,
                            [255, 246, 218, (250.0 * core) as u8],
                            camera,
                            forward,
                        );
                    }
                    geometry::glow(
                        &mut layer.glows,
                        p.pos,
                        p.radius * (1.0 + age),
                        [255, 146, 50, (weight * (1.0 - age) * 155.0) as u8],
                        camera,
                        forward,
                    );
                }
                KindFx::Dust => {
                    let opacity = (age * 9.0).min(1.0) * weight * (1.0 - age);
                    let radius = p.radius * (0.6 + age * 2.15);
                    geometry::glow(
                        &mut layer.particles,
                        p.pos,
                        radius,
                        [158, 147, 129, (opacity * 84.0) as u8],
                        camera,
                        forward,
                    );
                }
                KindFx::Glass | KindFx::Plastic => p.shard(view, weight, layer, camera, forward),
                KindFx::Chip => {
                    let tone = (p.seed * 37.0) as u8;
                    let shade = [144 + tone, 99 + tone, 53 + tone, (weight * 242.0) as u8];
                    let axis =
                        (p.vel.normalize_or_zero() + Vec3::Z * (p.age * 28.0 + p.seed * 6.0).sin()).normalize_or_zero();
                    let side = axis.cross(view).normalize_or_zero() * p.radius;
                    let length = axis * p.radius * (1.4 + 1.6 * p.seed);
                    EffectLayer::quad(
                        &mut layer.particles,
                        [p.pos - side - length, p.pos + side - length, p.pos + side + length, p.pos - side + length],
                        shade,
                    );
                }
            }
        }
    }
}

impl Particle {
    fn shard(&self, view: Vec3, weight: f32, layer: &mut EffectLayer, camera: Vec3, forward: Vec3) {
        let spin = self.age * (21.0 + 28.0 * self.seed) + self.seed * 63.0;
        let (sin, cos) = spin.sin_cos();
        let axis = Vec3::new(cos, sin, (spin * 0.71).sin()).normalize();
        let face = axis.cross(Vec3::new(-sin, cos, (spin * 0.41).cos())).normalize_or_zero();
        let side = face.cross(axis) * self.radius;
        let glint = face.dot(view.normalize_or_zero()).abs().powi(10);
        let shade = match self.kind {
            KindFx::Glass => {
                let value = (78.0 + glint * 156.0) as u8;
                if glint > 0.42 {
                    geometry::glow(
                        &mut layer.glows,
                        self.pos,
                        self.radius * 2.7,
                        [190, 228, 255, (glint * weight * 178.0) as u8],
                        camera,
                        forward,
                    );
                }
                [value, value + 12, value + 21, ((91.0 + 156.0 * glint) * weight) as u8]
            }
            _ => {
                let value = (33.0 + 55.0 * self.seed + glint * 32.0) as u8;
                [value, value + 2, value + 4, (weight * 242.0) as u8]
            }
        };
        let axis = axis * self.radius * (1.1 + 1.3 * self.seed);
        let p = self.pos;
        EffectLayer::quad(
            &mut layer.particles,
            [p - axis - side * 0.31, p - axis * 0.36 + side, p + axis, p - side * 0.48],
            shade,
        );
    }

    fn shaving(&self, camera: Vec3, forward: Vec3, layer: &mut EffectLayer, weight: f32, age: f32, relative: Vec3) {
        let view = self.pos - camera;
        let depth = view.dot(forward);
        let heat = (1.0 - age * age).powf(1.7);
        let green = 61.0 + heat * (124.0 + 53.0 * self.seed);
        let blue = 11.0 + heat * heat * (88.0 + 92.0 * self.seed);
        let strength = weight * (0.62 + 0.38 * heat);
        // Keep a narrow footprint after upscaling. Reduce energy as a grain shrinks below a pixel.
        let physical = self.radius * (1.0 - 0.32 * age);
        let width = physical.max((depth * 0.00121).min(0.018));
        let coverage = (physical / width).sqrt();
        let rgb = [255, green as u8, blue as u8, (strength * coverage * 255.0) as u8];
        // A fast-spinning sliver only catches the light for part of an exposure.
        // Desynchronise the glints without changing brightness randomly each frame.
        let phase = (self.seed * 97.0 + self.age * (12.0 + self.seed * 38.0)).sin();
        let shutter = (0.0048 + 0.0035 * phase).min(self.age + 0.0025);
        let exposure = match self.bounced {
            true => shutter * 0.55,
            false => shutter,
        };
        let ray = view.normalize_or(forward);
        let trail = (relative * exposure).clamp_length_max(0.34);
        // Bound the apparent length as a grain flies past the camera.
        let projected = trail.cross(ray).length();
        let max_length = depth * (0.010 + 0.006 * self.seed);
        let tail = self.pos - trail * (max_length / projected.max(max_length));
        let start = layer.streaks.len();
        geometry::streak(&mut layer.streaks, self.pos, tail, width, rgb, camera, forward);
        // Sample the continuous part of the shared streak mask: a small incandescent
        // shaving leaves an almost uniform dash over this short exposure.
        for v in &mut layer.streaks[start..] {
            let y = v.uv[1];
            v.detail[0] = (2.5 + 1.6 * heat) * (1.0 - 0.18 * y);
            v.uv[1] = 0.26 * y;
            if y > 0.5 {
                v.position = tail.lerp(Vec3::from(v.position), 0.73).to_array();
                v.color[1] = (green * 0.89) as u8;
                v.color[2] = (blue * 0.74) as u8;
            }
        }
        let end_on = 1.0 - (projected.min(max_length) / (width * 6.0)).min(1.0);
        // Only a foreshortened streak needs a distinct point. Keep individual halos
        // off the fine spray so adjacent streaks remain separate.
        if end_on > 0.0 {
            let alpha = (strength * coverage * end_on * 255.0) as u8;
            geometry::glow(&mut layer.glows, self.pos, width * 2.7, [255, rgb[1], rgb[2], alpha], camera, forward);
        }
        if self.seed > 0.76 && heat > 0.25 {
            geometry::glow(
                &mut layer.glows,
                self.pos,
                width * 6.5,
                [255, 163, 91, (strength * 74.0) as u8],
                camera,
                forward,
            );
        }
    }
}

/// Render only the spark component of a scripted group. Use the original
/// emitter's trajectory and clock, including tracked and stopped sources.
pub(in crate::scenes::world) struct SequenceView {
    pub camera: Vec3,
    pub forward: Vec3,
    pub motion: Vec3,
    pub tuning: Option<super::SparkTuning>,
}

impl SequenceView {
    pub(in crate::scenes::world) fn sparks(
        &self,
        emitter: &blackbox_particles::Emitter,
        glass: bool,
        layer: &mut EffectLayer,
        remaining: &mut usize,
    ) {
        use super::SparkTuning;
        let Some(tuning) = self.tuning else { return };
        let gain = SparkTuning::scale(tuning.brightness);
        if gain == 0.0 || tuning.impact == 0 {
            return;
        }
        for (sprite, velocity, life) in emitter.moving_sprites() {
            if *remaining == 0 {
                return;
            }
            let view = sprite.position - self.camera;
            let depth = view.dot(self.forward);
            if !(0.25..super::RANGE).contains(&depth) || sprite.color[3] == 0 || !velocity.is_finite() {
                continue;
            }
            let fade = ((super::RANGE - depth) / 18.0).min(1.0) * ((depth - 0.25) / 1.35).min(1.0);
            let weight = fade * gain * (f32::from(sprite.color[3]) / 255.0) * life.sqrt();
            if weight < 0.005 {
                continue;
            }
            *remaining -= 1;
            let radius = (sprite.half_size * 0.055).clamp(0.003, 0.008);
            let relative = (velocity - self.motion) * tuning.length_scale();
            if glass {
                // A glass glint is cooler and shorter than a hot metal shaving.
                let start = sprite.position;
                let end = start - (relative * 0.0035).clamp_length_max(0.10);
                let shade = [192, 224, 255, (weight * 213.0) as u8];
                geometry::streak(&mut layer.streaks, start, end, radius, shade, self.camera, self.forward);
                geometry::glow(&mut layer.glows, start, radius * 2.7, shade, self.camera, self.forward);
                continue;
            }
            let p = Particle {
                kind: KindFx::Hot,
                pos: sprite.position,
                prev: sprite.position,
                vel: velocity,
                drag: 0.0,
                radius,
                age: 1.0 - life,
                life: 1.0,
                bounced: false,
                seed: 0.5 + 0.45 * sprite.angle.sin(),
            };
            p.shaving(self.camera, self.forward, layer, weight, p.age, relative);
        }
    }
}

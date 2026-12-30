//! Mounts use the assembled body, including a replacement body kit. The same
//! local coordinates work on the showroom stand and on a moving, tilted car.
use super::{COLOR, Catalog, Effect, LAYOUT, POWER, Strip, TYPE, current};
use blackbox_gfx::{LightStrip, RenderBackend};
use glam::{Mat4, Vec3};
use nfsmw_data::car::{CarModel, customization::Selection, slot};

pub(crate) struct Mount {
    pub transform: Mat4,
    pub center: Vec3,
    pub half: Vec3,
    pub front: bool,
    pub rear: bool,
}

impl Mount {
    pub fn body(model: &CarModel, transform: Mat4) -> Option<Self> {
        let placed = model.placements.iter().find(|p| p.slot == slot::BODY)?;
        let solid = model.solids.get(&placed.solid)?;
        let min = Vec3::from_array(solid.bounds_min);
        let max = Vec3::from_array(solid.bounds_max);
        let half = (max - min) * 0.5;
        let mut center = placed.transform.transform_point3((max + min) * 0.5);
        // Keep the tubes above the contact patch even on a very low skirt.
        center.z = 0.21 - model.floor_height;
        Some(Self { transform, center, half, front: true, rear: true })
    }

    fn line(&self, x: f32, y: f32, axis: Vec3, length: f32, color: Vec3) -> LightStrip {
        LightStrip {
            center: self.transform.transform_point3(self.center + Vec3::new(x, y, 0.0)).to_array(),
            up: self.transform.transform_vector3(Vec3::Z).normalize_or_zero().to_array(),
            axis: self.transform.transform_vector3(axis).normalize_or_zero().to_array(),
            half_length: length,
            range: 1.85,
            color: color.to_array(),
        }
    }
}

fn linear(rgb: [u8; 3]) -> Vec3 {
    let c = Vec3::from_array(rgb.map(f32::from)) / 255.0;
    c * c
}

impl Catalog {
    pub fn submit(&self, renderer: &mut dyn RenderBackend, parts: &Selection, mount: &Mount, time: f32, darkness: f32) {
        let lines = self.lines(parts, mount, time, darkness);
        renderer.set_light_strips(&lines);
    }

    pub(super) fn lines(&self, parts: &Selection, mount: &Mount, time: f32, darkness: f32) -> Vec<LightStrip> {
        let program = &self.types[current(&self.types, parts, TYPE)].data;
        if program.effect == Effect::Off {
            return Vec::new();
        }
        let color = &self.colors[current(&self.colors, parts, COLOR)].data;
        let power = self.brightness[current(&self.brightness, parts, POWER)].data.gain;
        let layout = &self.placement[current(&self.placement, parts, LAYOUT)].data.strips;
        let phase = (time / program.period.unwrap_or(1.0) * std::f32::consts::TAU).cos();
        let wave = 0.5 + 0.5 * phase;
        let base = linear(color.rgb);
        let tint = match program.effect {
            Effect::Breathe => base * (0.14 + 0.86 * wave),
            Effect::Pulse => base * (0.10 + 0.90 * wave.powi(4)),
            Effect::Fade => base.lerp(linear(color.fade), wave),
            _ => base,
        } * (power * (0.12 + 1.85 * darkness.clamp(0.0, 1.0)));
        let x = mount.half.x.clamp(1.3, 3.0) - 0.12;
        let y = mount.half.y.clamp(0.62, 1.4) - 0.08;
        let scan = program.effect == Effect::Scan;
        let mut lines = Vec::with_capacity(4);
        if layout.contains(&Strip::Sides) {
            let (at, length) = match scan {
                true => (phase * x * 0.68, x * 0.19),
                false => (0.0, x * 0.72),
            };
            for side in [-y, y] {
                lines.push(mount.line(at, side, Vec3::X, length, tint));
            }
        }
        let gain = |end: f32| match scan {
            true => 0.06 + 0.94 * (0.5 + 0.5 * end * phase).powi(3),
            false => 1.0,
        };
        if layout.contains(&Strip::Front) && mount.front {
            lines.push(mount.line(x, 0.0, Vec3::Y, y * 0.8, tint * gain(1.0)));
        }
        if layout.contains(&Strip::Rear) && mount.rear {
            lines.push(mount.line(-x, 0.0, Vec3::Y, y * 0.8, tint * gain(-1.0)));
        }
        lines
    }
}

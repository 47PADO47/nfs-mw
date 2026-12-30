//! The light follows the assembled body, including a replacement body kit. The same local coordinates work on the
//! showroom stand and on a moving, tilted car.
use super::{COLOR, Catalog, Effect, LAYOUT, POWER, Strip, TYPE, current};
use blackbox_gfx::{RenderBackend, UnderbodyLight};
use glam::{Mat4, Vec3};
use nfsmw_data::car::{CarModel, customization::Selection, slot};

pub(crate) struct Mount {
    pub transform: Mat4,
    /// Middle of the body, at its lowest edge.
    pub center: Vec3,
    /// Half the length and width of the body at the sills.
    pub half: [f32; 2],
    pub clearance: f32,
    /// Front and rear: place relative to the center, and the tire's outer face.
    pub wheels: [[f32; 2]; 2],
    pub wheel_radius: f32,
    pub front: bool,
    pub rear: bool,
}

impl Mount {
    pub fn body(model: &CarModel, transform: Mat4) -> Option<Self> {
        let placed = model.placements.iter().find(|p| p.slot == slot::BODY)?;
        let solid = model.solids.get(&placed.solid)?;
        let min = placed.transform.transform_point3(Vec3::from_array(solid.bounds_min));
        let max = placed.transform.transform_point3(Vec3::from_array(solid.bounds_max));
        let half = (max - min).abs() * 0.5;
        // Sensible limits for a body with a low tray or without floor data.
        let clearance = (min.z.min(max.z) + model.floor_height).clamp(0.10, 0.32);
        let middle = (max + min) * 0.5;
        let center = Vec3::new(middle.x, middle.y, clearance - model.floor_height);
        let (mut wheels, mut wheel_radius) = ([[half.x * 0.6, half.y - 0.04], [half.x * -0.6, half.y - 0.04]], 0.33);
        let mut width = half.y;
        if let Some(setup) = &model.wheel_setup {
            let [fl, fr, rr, rl] = setup.tire_offsets;
            let end = |a: [f32; 4], b: [f32; 4]| [0.5 * (a[0] + b[0]) - center.x, 0.5 * (a[1].abs() + b[1].abs())];
            wheels = [end(fl, fr), end(rl, rr)];
            wheel_radius = 0.25 * (fl[3] + fr[3] + rl[3] + rr[3]);
            // Mirrors make the bounds wider than the sills are.
            width = width.min(wheels[0][1].max(wheels[1][1]) + 0.05);
        }
        let half = [half.x.clamp(1.3, 3.5), width.clamp(0.6, 1.4)];
        Some(Self { transform, center, half, clearance, wheels, wheel_radius, front: true, rear: true })
    }
}

/// Deepens a swatch for a light: enough that it stays saturated on gray asphalt, without turning orange into red.
fn linear(rgb: [u8; 3]) -> Vec3 {
    (Vec3::from_array(rgb.map(f32::from)) / 255.0).powf(1.4)
}

impl Catalog {
    pub fn submit(&self, renderer: &mut dyn RenderBackend, parts: &Selection, mount: &Mount, time: f32, darkness: f32) {
        renderer.set_underbody_lights(self.light(parts, mount, time, darkness).as_slice());
    }

    pub(super) fn light(&self, parts: &Selection, mount: &Mount, time: f32, darkness: f32) -> Option<UnderbodyLight> {
        let program = &self.types[current(&self.types, parts, TYPE)].data;
        if program.effect == Effect::Off {
            return None;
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
        let gain = |strip, works: bool, gain| if works && layout.contains(&strip) { gain } else { 0.0 };
        Some(UnderbodyLight {
            center: mount.transform.transform_point3(mount.center).to_array(),
            axis: mount.transform.transform_vector3(Vec3::X).normalize_or_zero().to_array(),
            up: mount.transform.transform_vector3(Vec3::Z).normalize_or_zero().to_array(),
            half: mount.half,
            clearance: mount.clearance,
            wheels: mount.wheels,
            wheel_radius: mount.wheel_radius,
            // The bumper tubes sit deeper behind the valance than the ones along the sills.
            gains: [
                gain(Strip::Sides, true, 1.0),
                gain(Strip::Front, mount.front, 0.72),
                gain(Strip::Rear, mount.rear, 0.72),
            ],
            sweep: (program.effect == Effect::Scan).then_some(phase * mount.half[0]),
            color: tint.to_array(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::garage::light_kit::{active, test_catalog};

    #[test]
    fn scan_runs_bumper_to_bumper_and_brightness_only_changes_the_color() {
        test_catalog(true);
        let kit = active().unwrap();
        let mount = Mount {
            transform: Mat4::IDENTITY,
            center: Vec3::ZERO,
            half: [2.2, 0.95],
            clearance: 0.12,
            wheels: [[1.35, 0.9], [-1.25, 0.9]],
            wheel_radius: 0.33,
            front: true,
            rear: true,
        };
        let mut parts = Selection::default();
        parts.slots.insert(TYPE.into(), "scan".into());
        assert_eq!(kit.light(&parts, &mount, 0.0, 1.0).unwrap().sweep, Some(2.2));
        assert!((kit.light(&parts, &mount, 1.2, 1.0).unwrap().sweep.unwrap() + 2.2).abs() < 1e-4);
        parts.slots.insert(TYPE.into(), "solid".into());
        let medium = kit.light(&parts, &mount, 0.0, 1.0).unwrap();
        assert_eq!(medium.sweep, None);
        for (id, multiplier) in [("dim", 0.5), ("bright", 1.65)] {
            parts.slots.insert(POWER.into(), id.into());
            let light = kit.light(&parts, &mount, 0.0, 1.0).unwrap();
            assert_eq!(light, UnderbodyLight { color: light.color, ..medium });
            assert!((light.color[2] - medium.color[2] * multiplier).abs() < 0.0001);
        }
    }
}

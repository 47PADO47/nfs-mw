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
    /// Inner edges of the tire openings, relative to the body center.
    pub sill: std::ops::Range<f32>,
    pub front: bool,
    pub rear: bool,
}

fn mount_height(bottom: f32, floor: f32) -> f32 {
    (bottom + floor + 0.045).clamp(0.15, 0.34) - floor
}

impl Mount {
    pub fn body(model: &CarModel, transform: Mat4) -> Option<Self> {
        let placed = model.placements.iter().find(|p| p.slot == slot::BODY)?;
        let solid = model.solids.get(&placed.solid)?;
        let min = Vec3::from_array(solid.bounds_min);
        let max = Vec3::from_array(solid.bounds_max);
        let half = (max - min) * 0.5;
        let mut center = placed.transform.transform_point3((max + min) * 0.5);
        // Tuck the tubes just above the fitted body's lower edge. Use
        // sensible limits for bodies with a low tray or missing floor data.
        let bottom = placed.transform.transform_point3(min).z;
        center.z = mount_height(bottom, model.floor_height);
        // Body kits can move the midpoint of the shell relative to the axles.
        // Keep the entire scan between the inner tire edges on either side.
        let sill = model.wheel_setup.as_ref().and_then(|setup| {
            let [fl, fr, rr, rl] = setup.tire_offsets;
            let start = (rr[0] + rr[3]).max(rl[0] + rl[3]) - center.x;
            let end = (fl[0] - fl[3]).min(fr[0] - fr[3]) - center.x;
            (start >= -half.x && end <= half.x && end - start > 0.4).then_some(start..end)
        });
        let sill = sill.unwrap_or(-0.43 * half.x..0.43 * half.x);
        Some(Self { transform, center, half, sill, front: true, rear: true })
    }

    fn line(&self, x: f32, y: f32, axis: Vec3, length: f32, color: Vec3) -> LightStrip {
        LightStrip {
            center: self.transform.transform_point3(self.center + Vec3::new(x, y, 0.0)).to_array(),
            up: self.transform.transform_vector3(Vec3::Z).normalize_or_zero().to_array(),
            axis: self.transform.transform_vector3(axis).normalize_or_zero().to_array(),
            half_length: length,
            // The crosswise bumper lamps have a diffuser behind the valance.
            diffused: axis == Vec3::Y,
            // Includes the image reflected on a wet surface. The direct
            // light is confined to a much smaller pool by the receiver.
            range: 1.65,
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
        // Mount inboard of the lips. Stop the side tubes before the tires,
        // including the moving segment at either end of its scan.
        let x = mount.half.x.clamp(1.3, 3.0) - 0.16;
        let y = mount.half.y.clamp(0.62, 1.4) - 0.10;
        let scan = program.effect == Effect::Scan;
        let mut lines = Vec::with_capacity(4);
        if layout.contains(&Strip::Sides) {
            let mid = mount.sill.start.midpoint(mount.sill.end);
            let half = (mount.sill.end - mount.sill.start) * 0.5;
            let (at, length) = match scan {
                true => (mid + phase * half * 0.73, half * 0.27),
                false => (mid, half),
            };
            for side in [-y, y] {
                lines.push(mount.line(at, side, Vec3::X, length, tint));
            }
        }
        // The shorter bumper tubes are recessed behind the valance.
        let gain = |end: f32| match scan {
            true => 0.04 + 0.56 * (0.5 + 0.5 * end * phase).powi(3),
            false => 0.60,
        };
        if layout.contains(&Strip::Front) && mount.front {
            lines.push(mount.line(x - 0.07, 0.0, Vec3::Y, y * 0.85, tint * gain(1.0)));
        }
        if layout.contains(&Strip::Rear) && mount.rear {
            lines.push(mount.line(-x + 0.07, 0.0, Vec3::Y, y * 0.85, tint * gain(-1.0)));
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::garage::light_kit::{active, test_catalog};

    #[test]
    fn side_tubes_stay_between_the_wheels_during_a_scan() {
        test_catalog(true);
        let kit = active().unwrap();
        let body = Mount {
            transform: Mat4::IDENTITY,
            center: Vec3::Z * 0.15,
            half: Vec3::new(2.2, 1.0, 0.65),
            sill: -0.8..1.1,
            front: true,
            rear: true,
        };
        let mut parts = Selection::default();
        parts.slots.insert(LAYOUT.into(), "sides".into());
        for effect in ["solid", "scan"] {
            parts.slots.insert(TYPE.into(), effect.into());
            for time in [0.0, 0.6, 1.2] {
                let lines = kit.lines(&parts, &body, time, 1.0);
                assert_eq!(lines.len(), 2);
                for strip in lines {
                    assert!(strip.center[0] - strip.half_length >= body.sill.start - 1e-5);
                    assert!(strip.center[0] + strip.half_length <= body.sill.end + 1e-5);
                    assert!(strip.center[1].abs() < body.half.y);
                }
            }
        }
    }

    #[test]
    fn strip_height_tracks_clearance_and_brightness_only_changes_flux() {
        let floor = 0.30;
        let low = mount_height(-0.25, floor) + floor;
        let high = mount_height(-0.06, floor) + floor;
        assert!((low - 0.15).abs() < 1e-5);
        assert!((high - 0.285).abs() < 1e-5);
        assert!((mount_height(0.6, floor) + floor - 0.34).abs() < 1e-5);

        test_catalog(true);
        let kit = active().unwrap();
        let mut parts = Selection::default();
        parts.slots.insert(TYPE.into(), "solid".into());
        for h in [low, high] {
            let mount = Mount {
                transform: Mat4::IDENTITY,
                center: Vec3::Z * h,
                half: Vec3::new(2.1, 0.9, 0.6),
                sill: -0.9..0.9,
                front: true,
                rear: true,
            };
            let medium = kit.lines(&parts, &mount, 0.0, 1.0);
            assert!(medium[..2].iter().all(|strip| !strip.diffused));
            assert!(medium[2..].iter().all(|strip| strip.diffused));
            for (id, multiplier) in [("dim", 0.5), ("bright", 1.65)] {
                parts.slots.insert(POWER.into(), id.into());
                let lines = kit.lines(&parts, &mount, 0.0, 1.0);
                assert_eq!(lines.len(), 4);
                for (line, base) in lines.iter().zip(&medium) {
                    assert_eq!(*line, LightStrip { color: line.color, ..*base });
                    assert!((line.color[2] - base.color[2] * multiplier).abs() < 0.0001);
                }
            }
            parts.slots.remove(POWER);
        }
    }
}

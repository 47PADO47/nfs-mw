//! Short-lived displaced gas at the two edges of an actual nitrous burn.
use blackbox_gfx::FlameVolume;
use glam::{Mat4, Vec3};

#[derive(Default)]
pub(super) struct Surge {
    age: f32,
    visual_age: Option<f32>,
    amplitude: f32,
    releasing: bool,
}

impl Surge {
    pub fn step(&mut self, dt: f32, burning: bool, was_burning: bool, pressure: f32) {
        self.age += dt;
        if burning == was_burning {
            return;
        }
        // A brief tap leaves only its ignition cloud.
        if !burning && self.age < 0.22 {
            return;
        }
        self.age = 0.0;
        self.visual_age = None;
        self.releasing = !burning;
        self.amplitude = match burning {
            true => 1.0,
            false => 0.82 * pressure.min(1.0),
        };
    }

    pub fn present(&mut self, dt: f32) {
        self.visual_age = Some(self.visual_age.map_or(self.age, |age| age + dt));
    }

    pub fn phase(&self) -> Option<f32> {
        let phase = self.visual_age.unwrap_or(self.age) / 0.29;
        (self.amplitude > 0.0 && phase < 1.0).then_some(phase)
    }

    /// Short pressure peak, separate from the longer-lived displaced gas.
    pub fn kick(&self) -> f32 {
        if self.releasing || self.amplitude == 0.0 {
            return 0.0;
        }
        let t = self.visual_age.unwrap_or(self.age) / 0.040;
        t * (1.0 - t).exp()
    }

    pub fn gas(&self, jet: &FlameVolume, phase: f32, length: f32, width: f32, brightness: f32) -> FlameVolume {
        let mut gas = jet.clone();
        let marker = jet.to_world;
        let root = marker.transform_point3(Vec3::NEG_Y * 0.5);
        let x = marker.x_axis.truncate().normalize();
        let y = marker.y_axis.truncate().normalize();
        let z = marker.z_axis.truncate().normalize();
        let bend = marker.transform_vector3(jet.appearance.bend);
        let rise = Vec3::Z * length * 0.22 * phase * phase;
        let flow = (jet.time * 0.22 + jet.seed).sin();
        let drift = (x * flow + z * (jet.seed - jet.time * 0.19).cos()) * width * phase * 0.27;
        let centre = root + y * length * (0.18 + 0.98 * phase) + rise + drift + bend * (phase * 1.4);
        let diameter = width * (0.59 + 1.53 * phase);
        let depth = length * (0.36 + 0.59 * phase);
        gas.to_world = Mat4::from_cols(
            (x * diameter).extend(0.0),
            (y * depth).extend(0.0),
            (z * diameter).extend(0.0),
            centre.extend(1.0),
        );
        let envelope = (phase * 3.2).min(1.0) * (1.0 - phase * phase).powi(2);
        gas.intensity = self.amplitude * brightness * 0.72 * envelope;
        gas.appearance.radial_scale = 1.0;
        gas.appearance.bend = Vec3::ZERO;
        if self.releasing {
            gas.seed += 4.93;
        }
        gas.appearance.billow = Some(blackbox_gfx::FlameBillow { origin: root, phase });
        gas
    }
}

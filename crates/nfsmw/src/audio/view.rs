//! Actual listener/camera context for the dynamic mixer and contact voices.
use glam::Vec3;

/// Thunder of a strike that was seen. A new number is a new thunder.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Thunderclap {
    pub number: u32,
    pub cloud: Vec3,
    pub close: bool,
    /// Loudness against the recording's own, by distance.
    pub gain: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioView {
    /// Set while visible lightning decides when it thunders; `None` leaves that to the original's timer.
    pub lightning: Option<Thunderclap>,
    pub rain_intensity: f32,
    pub weather_streaming: bool,
    /// The player body whose contacts this frame carries.
    pub(crate) car_identity: Option<u64>,
    pub car_position: Vec3,
    pub car_forward: Vec3,
    pub camera_position: Vec3,
    pub camera_forward: Vec3,
    pub camera_state: u8,
    pub view_value: i32,
    pub environment: super::environment::EnvironmentContext,
    pub speedbreaker: bool,
    pub(crate) options: super::volume::Options,
    pub(crate) stream_mix: Option<super::stream_levels::Shared>,
    pub(crate) speedbreaker_mix: Option<super::speedbreaker::Mode>,
}

impl Default for AudioView {
    fn default() -> Self {
        Self {
            lightning: None,
            rain_intensity: 0.0,
            weather_streaming: false,
            car_identity: None,
            car_position: Vec3::ZERO,
            car_forward: Vec3::X,
            camera_position: Vec3::new(-5.6, 0.0, 0.0),
            camera_forward: Vec3::X,
            camera_state: 0,
            view_value: 32767,
            environment: Default::default(),
            speedbreaker: false,
            speedbreaker_mix: None,
            options: Default::default(),
            stream_mix: None,
        }
    }
}

impl super::Audio {
    /// Share the latest completed envelopes with every voice, including new ones.
    pub(super) fn mix_view(&self, mut view: AudioView) -> AudioView {
        view.options = self.options();
        view.speedbreaker_mix = self.speedbreaker.snapshot();
        view.stream_mix = self.stream_levels.snapshot();
        view
    }
}

impl AudioView {
    pub(super) fn publish_mix(&self, mixer: &mut blackbox_mixmap::Mixer) {
        self.options.publish(mixer);
        super::speedbreaker::publish(mixer, self);
        super::stream_levels::publish(mixer, self.stream_mix);
    }

    pub fn distances(self, point: Vec3) -> [i32; 4] {
        let car = point - self.car_position;
        let camera = point - self.camera_position;
        [
            (car.x.hypot(car.y) * 100.0) as i32,
            (camera.x.hypot(camera.y) * 100.0) as i32,
            azimuth(car, self.car_forward),
            azimuth(camera, self.camera_forward),
        ]
    }

    pub fn point(self, forward: f32, left: f32) -> Vec3 {
        self.car_position + self.car_forward * forward + Vec3::Z.cross(self.car_forward) * left
    }
}

pub(super) fn azimuth(offset: Vec3, forward: Vec3) -> i32 {
    let forward = Vec3::new(forward.x, forward.y, 0.0).normalize_or_zero();
    let offset = Vec3::new(offset.x, offset.y, 0.0);
    let angle = offset.dot(Vec3::Z.cross(forward)).atan2(offset.dot(forward));
    let turn = (angle.abs() / std::f32::consts::TAU * 65536.0) as i32 & 65535;
    if angle > 0.0 { !turn & 65535 } else { turn }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn listener_mix_uses_planar_positions_even_with_a_high_camera_and_pitched_car() {
        let flat = AudioView::default();
        let raised = AudioView {
            camera_position: flat.camera_position + Vec3::Z * 100.0,
            camera_forward: Vec3::new(1.0, 0.0, -1.0).normalize(),
            car_forward: Vec3::new(1.0, 0.0, 1.0).normalize(),
            ..flat
        };
        let point = Vec3::new(2.0, 1.0, 30.0);
        assert_eq!(flat.distances(point), raised.distances(point));
    }
}

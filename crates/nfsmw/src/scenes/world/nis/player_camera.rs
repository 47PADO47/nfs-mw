//! The NIS player's camera: the track's sample at the scene's time, placed in render space (car-space keys on the
//! scene's camera car, `player_cars.rs`), the orbit for a scene with no usable sample, and the letterbox.

#[path = "camera_shake.rs"]
mod shake;

use blackbox_chunk::ice::CameraSample;

use super::{NisPlayer, Playing, camera};
use crate::scenes::world::scene_space::{place_on_car, roll};
use crate::viewer::camera::Lens;
use crate::viewer::camera::original;
use glam::Vec3;

impl Playing {
    /// Whether the camera is in another shot than when this was last asked. Joined keys are one shot: its picture
    /// goes on, and only a cut may drop what the renderer keeps of the frames before.
    pub(super) fn enters_shot(&mut self) -> bool {
        let sample = self.camera.as_ref().and_then(|track| camera::track_sample(track, self.run.scene_time()));
        let shot = sample.map(|sample| sample.shot);
        std::mem::replace(&mut self.shot, shot) != shot
    }
}

impl NisPlayer {
    /// The camera sample of the scene now, from its track. `None` with no track, or when the track has no sample.
    pub(super) fn sample(&self) -> Option<CameraSample> {
        let playing = self.play.as_ref()?;
        camera::track_sample(playing.camera.as_ref()?, playing.run.scene_time())
    }

    pub(in crate::scenes::world::nis) fn update_camera_motion(&mut self, world: &blackbox_collision::CollisionWorld) {
        let Some(sample) = self.sample() else { return };
        let Some((at, turn)) = self.camera_frame() else { return };
        let Some(playing) = self.play.as_mut() else { return };
        let place = |space, point| place_on_car(&playing.anchor, space, point, Some((at, turn)));
        let Some(eye) = place(sample.eye_space, sample.eye) else { return };
        let Some(target) = place(sample.look_space, sample.look) else { return };
        let motion = &mut playing.memory.camera_motion;
        motion.follow(at, playing.run.scene_time(), sample.car_lag);
        motion.constrain(world, eye, target, &sample);
    }

    /// The camera of the scene now, `aspect` being width over height. A scene whose track gives no camera (no track, or
    /// a point in a space that is not placed) plays the slow orbit instead.
    pub fn lens(&self, aspect: f32) -> Option<Lens> {
        let playing = self.play.as_ref()?;
        let car = self.camera_frame();
        let track = self.sample().and_then(|sample| {
            let motion = &playing.memory.camera_motion;
            let eye = place_on_car(&playing.anchor, sample.eye_space, sample.eye, car)? + motion.eye_offset();
            let target = place_on_car(&playing.anchor, sample.look_space, sample.look, car)? + motion.offset;
            let up = roll(Vec3::Z, (target - eye).normalize_or_zero(), sample.roll);
            Some(original::native_lens(original::Sample { eye, target, up, fov_bangle: f32::from(sample.fov) }, aspect))
        });
        let fraction = playing.run.elapsed() / playing.run.clock().duration();
        Some(match (track, self.sample()) {
            (Some(mut lens), Some(sample)) => {
                if let blackbox_gfx::Projection::PerspectiveInfiniteReverse { near, .. } = &mut lens.projection {
                    *near = scene_near(&sample);
                }
                if let Some(key) = playing.camera.as_ref().and_then(|track| track.keys.get(sample.effects.key)) {
                    shake::apply(&mut lens, key, sample, playing.run.scene_time());
                }
                lens
            }
            _ => camera::orbit(&playing.focus, fraction, aspect),
        })
    }

    /// The letterbox bar height as a fraction of the screen at the scene's time; 0 when the scene has no bars.
    pub fn letterbox(&self) -> f32 {
        self.sample().map_or(0.0, |sample| sample.letterbox)
    }
}

fn scene_near(sample: &CameraSample) -> f32 {
    sample.near_clip.filter(|n| n.is_finite() && *n > 0.0).unwrap_or(0.5)
}

impl NisPlayer {
    pub(in crate::scenes::world) fn depth_of_field(&self) -> Option<blackbox_gfx::DepthOfField> {
        let sample = self.sample()?;
        focus_limits(sample.fov, sample.effects.distance, sample.effects.aperture, scene_near(&sample))
    }
}

/// Convert the field of view back to the effective lens before applying the aperture
/// (docs/specs/nis-optics.md). Work in millimetres until the final division.
fn focus_limits(fov: u16, distance: f32, aperture: f32, clip: f32) -> Option<blackbox_gfx::DepthOfField> {
    if !(0.0..37.0).contains(&aperture) || !distance.is_finite() || fov < 2 {
        return None;
    }
    let half = f32::from(fov / 2) * (std::f32::consts::TAU / 65536.0);
    let lens = blackbox_chunk::ice::SENSOR_HALF_WIDTH / half.tan();
    let stop = (aperture.round().min(36.0) / 6.0).exp2();
    let hyper = lens * lens / (stop * 0.03) + lens;
    let subject = distance.max(0.01) * 1000.0;
    let numerator = (hyper - lens) * subject;
    let near = numerator / (hyper + subject - 2.0 * lens) * 0.001;
    let mut far = if hyper - subject > 0.00001 { numerator / (hyper - subject) * 0.001 } else { 100_000.0 };
    if far < near {
        far = near + 0.01;
    }
    Some(blackbox_gfx::DepthOfField { near, far, clip })
}

#[cfg(test)]
mod optics_tests {
    use super::*;

    #[test]
    fn disabled_and_invalid_keys_give_no_focus() {
        for aperture in [37.0, -1.0, f32::NAN] {
            assert!(focus_limits(6620, 5.158, aperture, 0.5).is_none());
        }
        assert!(focus_limits(0, 1.0, 1.0, 0.5).is_none());
    }

    #[test]
    fn camera_distance_limits_match_measured_intervals() {
        for (fov, subject, index, center, width) in [
            (6620, 5.158, 23.0, 35.874, 66.390),
            (2206, 21.671, 15.0, 22.252, 7.189),
            (2938, 7.22073, 32.6, 17.188, 26.179),
        ] {
            let limits = focus_limits(fov, subject, index, 0.5).unwrap();
            assert!(((limits.near + limits.far) * 0.5 - center).abs() < 0.01);
            assert!((limits.far - limits.near - width).abs() < 0.01);
        }
        assert_eq!(focus_limits(6620, 1000.0, 0.0, 0.5).unwrap().far, 100_000.0);
    }
}

//! The NIS player's camera: the track's sample at the scene's time, placed in render space (car-space keys on the
//! scene's camera car, `player_cars.rs`), the orbit for a scene with no usable sample, and the letterbox.

use blackbox_chunk::ice::CameraSample;

use super::{NisPlayer, camera};
use crate::scenes::world::scene_space::{place_on_car, roll};
use crate::viewer::camera::Lens;
use crate::viewer::camera::original;
use glam::Vec3;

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
        Some(track.unwrap_or_else(|| camera::orbit(&playing.focus, fraction, aspect)))
    }

    /// The letterbox bar height as a fraction of the screen at the scene's time; 0 when the scene has no bars.
    pub fn letterbox(&self) -> f32 {
        self.sample().map_or(0.0, |sample| sample.letterbox)
    }
}

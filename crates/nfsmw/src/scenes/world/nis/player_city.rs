//! The city round a scene's camera (`docs/specs/nis-player.md` section 4.2). A scene is read ahead while a movie, a card or
//! the loading screen is up, and the camera's next places are named, so that the city is there when the scene or its next
//! shot starts. A scene whose city is late all the same stays black until it is there.

use blackbox_chunk::ice::Track;
use blackbox_nis::Playback;
use game_install::GameDir;

use super::cars_api::camera_slot;
use super::{CarTrack, Loading, NisKind, NisPlayer, Plan, camera};
use crate::scenes::world::residency::RoutePlace;
use crate::scenes::world::scene_space::{Anchor, lens_on_car};

/// The longest a scene waits for the city, real seconds. [ours] A section that never loads must not hold it for good.
const LONGEST_WAIT: f32 = 4.0;
/// How far ahead the camera's places are named, in steps, and the scene seconds between two steps. [ours]
const STEPS_AHEAD: u8 = 6;
const STEP_SECS: f32 = 0.5;
/// The picture's shape for a camera place's field of view: it says how far off fine textures count, so near is enough. [ours]
const ASPECT: f32 = 16.0 / 9.0;

/// Whether the scene still waits for the city.
#[derive(Debug, Default)]
pub(super) struct CityWait {
    over: bool,
    /// The city is there; the wait ends with this frame.
    loaded: bool,
    waited: f32,
}

impl CityWait {
    #[cfg(test)]
    pub(super) fn over() -> Self {
        Self { over: true, ..Self::default() }
    }

    pub(super) fn is_waiting(&self) -> bool {
        !self.over
    }

    /// Whether the scene is held for this frame of `dt` seconds. The frame that ends the wait is held too: its time passed
    /// before the ready counter began. The opening requests its take when this counter expires.
    pub(super) fn hold(&mut self, dt: f32) -> bool {
        if self.over {
            return false;
        }
        self.waited += dt;
        self.over = self.loaded || self.waited >= LONGEST_WAIT;
        true
    }
}

/// A scene read before it is played, under the movie, the card or the loading screen before it.
pub(super) struct Early {
    scene: String,
    track: u32,
    /// `None` when the scene cannot be read; it is not tried again until it is played.
    loading: Option<Loading>,
}

impl NisPlayer {
    /// Tells the scene whether the city round its camera is loaded. The first time it is, the scene goes on.
    pub fn note_city(&mut self, loaded: bool) {
        if let Some(playing) = self.play.as_mut() {
            playing.city.loaded |= loaded;
        }
    }

    /// The wait for the city is behind the scene.
    #[cfg(test)]
    pub(super) fn end_city_wait(&mut self) {
        if let Some(playing) = self.play.as_mut() {
            playing.city = CityWait::over();
        }
    }

    /// Reads the scene `scene`, which plays next, so that it and its city are there when it does. Asked every frame.
    pub fn read_ahead(&mut self, dir: &GameDir, scene: &str, track: u32, marker: Anchor) {
        if self.is_playing() {
            return;
        }
        if let Some(early) = self.early.as_mut().filter(|early| early.scene == scene && early.track == track) {
            if let Some(loading) = early.loading.as_mut() {
                loading.look();
            }
            return;
        }
        let loading = read_with_voice(dir, scene, marker, NisKind::of_scene(scene), track);
        let loading = loading.inspect_err(|error| log::warn!("NIS {scene}: not read ahead: {error}")).ok();
        self.early = Some(Early { scene: scene.to_owned(), track, loading });
    }

    /// Drops the scene read ahead: nothing plays it any more.
    pub fn forget_ahead(&mut self) {
        self.early = None;
    }

    /// The scene `scene` as it was read ahead, or a new read of it.
    pub(super) fn take_early(
        &mut self,
        dir: &GameDir,
        scene: &str,
        marker: Anchor,
        kind: NisKind,
        track: u32,
    ) -> Result<Loading, String> {
        let early = self.early.take().and_then(|early| early.loading).filter(|loading| loading.is_for(scene, track));
        let Some(mut loading) = early else { return read_with_voice(dir, scene, marker, kind, track) };
        loading.place_at(marker, kind);
        Ok(loading)
    }

    /// The map positions the view reaches over the next seconds, soonest first: the camera's of the scene that plays or
    /// comes next. Past the scene's end it is `after`, where the view goes then. Empty when there is no scene.
    pub fn camera_ahead(&self, after: Option<[f32; 2]>) -> Vec<RoutePlace> {
        let Some(playing) = self.play.as_ref() else {
            let next = self.loading.as_ref().or_else(|| self.early.as_ref()?.loading.as_ref());
            return next.map_or_else(Vec::new, |loading| loading.places().to_vec());
        };
        let left = playing.run.clock().duration() - playing.run.elapsed();
        let step = |step: u8| {
            let ahead = f32::from(step) * STEP_SECS;
            if ahead > left {
                return after.map(|at| RoutePlace { at: at.into(), half_tangent: None });
            }
            let time = playing.run.scene_time() + ahead;
            camera_place(playing.camera.as_ref()?, &playing.anchor, &playing.cars, time)
        };
        (1..=STEPS_AHEAD).filter_map(step).collect()
    }
}

/// Starts to read a scene; its voice decodes meanwhile.
fn read_with_voice(dir: &GameDir, scene: &str, marker: Anchor, kind: NisKind, track: u32) -> Result<Loading, String> {
    let loading = Loading::start(dir, scene, marker, kind, track)?;
    crate::audio::nis::prefetch(dir, scene);
    Ok(loading)
}

/// The map positions of the camera over the first seconds of `plan`, whose cars run on `cars`.
pub fn first_places(plan: &Plan, cars: &[CarTrack]) -> Vec<RoutePlace> {
    let Some(camera) = plan.camera.as_ref() else { return Vec::new() };
    let start = Playback::new(plan.clock, false).scene_time();
    let time = |step: u8| start + f32::from(step) * STEP_SECS;
    (0..=STEPS_AHEAD).filter_map(|step| camera_place(camera, &plan.anchor, cars, time(step))).collect()
}

/// The camera's place and lens at the scene time `time`, on its car's recorded path when it follows one.
fn camera_place(camera: &Track, anchor: &Anchor, cars: &[CarTrack], time: f32) -> Option<RoutePlace> {
    let sample = camera::track_sample(camera, time)?;
    let car = cars.iter().find(|car| car.slot == camera_slot()).map(|car| car.spot(anchor, time));
    let car = car.map(|spot| (spot.position, spot.rotation));
    let lens = lens_on_car(anchor, &sample, car, ASPECT)?;
    let half_tangent = (lens.fov_y_degrees.to_radians() * 0.5).tan();
    Some(RoutePlace { at: lens.position.truncate(), half_tangent: Some(half_tangent) })
}

#[cfg(test)]
mod tests {
    use super::super::SETTLE_SECS;
    use super::super::tests::settling_scene;
    use super::*;

    #[test]
    fn a_scene_stays_black_and_silent_until_the_city_is_there() {
        let mut nis = settling_scene();
        nis.note_city(false);
        nis.advance(1.0);
        assert_eq!((nis.scene_time(), nis.screen().black_alpha()), (Some(0.0), 1.0));
        assert!(nis.audio_request().is_none(), "the voice starts with the settle");
        nis.note_city(true);
        nis.advance(0.1);
        assert!(nis.audio_request().is_some());
        nis.advance(SETTLE_SECS);
        assert_eq!(
            (nis.scene_time(), nis.screen().black_alpha()),
            (Some(0.0), 1.0),
            "the whole settle follows the voice"
        );
        nis.note_city(false);
        nis.advance(0.25);
        assert_eq!(nis.scene_time(), Some(0.25), "a section missing later never stops a scene");
    }

    #[test]
    fn a_city_that_never_loads_holds_a_scene_for_a_limited_time() {
        let mut nis = settling_scene();
        nis.advance(LONGEST_WAIT);
        nis.advance(SETTLE_SECS + 0.5);
        assert!(nis.scene_time().is_some_and(|time| (time - 0.5).abs() < 1e-4));
    }

    #[test]
    fn the_places_ahead_end_where_the_view_goes_after_the_scene() {
        let mut nis = settling_scene();
        assert!(NisPlayer::default().camera_ahead(Some([1.0, 2.0])).is_empty());
        nis.note_city(true);
        let early = nis.camera_ahead(Some([9000.0, 0.0]));
        assert_eq!(early.len(), usize::from(STEPS_AHEAD));
        assert_ne!(early[0].at.x, 9000.0);
        assert!(early[0].half_tangent.is_some(), "the shot's own lens");
        let length = nis.play.as_ref().unwrap().run.clock().duration();
        nis.advance(0.0);
        nis.advance(SETTLE_SECS + length - 0.1);
        assert!(nis.camera_ahead(Some([9000.0, 0.0])).iter().all(|place| place.at.x == 9000.0));
    }
}

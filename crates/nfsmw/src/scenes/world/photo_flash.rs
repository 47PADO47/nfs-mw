//! What the shutter does to the win photo (`photo_shot.rs`) under a look that shows the photo on a page of its own
//! (`docs/specs/race-finish-effects.md` section 3.1): the picture starts overexposed and settles, a flash at the camera
//! lights the car at night, and the picture of a win moves in slowly. The original's page leaves the picture alone, and so
//! do the looks that keep it.

use blackbox_gfx::{ColourLook, LocalLight, RenderBackend};
use glam::Vec3;

use super::WorldScene;
use crate::viewer::PhotoMoment;

/// How long the picture is overexposed, seconds, and by how much it starts; then the same with fewer flashes.
const SETTLE: (f32, f32) = (0.75, 1.15);
const CALM: (f32, f32) = (1.20, 0.20);
/// How much brighter the picture stays in the dark, besides the flash's own light.
const NIGHT_LIFT: f32 = 0.30;
/// How dark full rain counts, against a night.
const RAIN_DARK: f32 = 0.35;
/// How far the picture of a win moves in, as a share of its field of view, and how long that takes, seconds.
const PUSH: (f32, f32) = (0.08, 9.0);
/// The flash: its place over the lens, its reach, both in metres, and its light at rest and on the shutter.
const OVER_LENS: f32 = 0.35;
const REACH: f32 = 24.0;
const LIGHT: (f32, f32) = (1.25, 1.6);
const TINT: Vec3 = Vec3::new(1.0, 0.97, 0.92);
/// The cosines of its cone: as wide as the finish cameras see.
const CONE: (f32, f32) = (0.55, 0.90);

/// How the picture stands since the shutter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Exposure {
    won: bool,
    calm: bool,
    age: f32,
}

impl Exposure {
    pub fn new(won: bool, calm: bool) -> Self {
        Self { won, calm, age: 0.0 }
    }

    /// Moves it on; true while the picture still changes.
    pub fn advance(&mut self, dt: f32) -> bool {
        let settled = self.age >= self.settle().0;
        let pushed = !self.won || self.age >= PUSH.1;
        self.age += dt;
        !(settled && pushed)
    }

    fn settle(&self) -> (f32, f32) {
        match self.calm {
            true => CALM,
            false => SETTLE,
        }
    }

    /// What is left of the overexposure, 1 on the shutter and 0 once it has settled.
    fn burst(&self) -> f32 {
        let left = (1.0 - self.age / self.settle().0).clamp(0.0, 1.0);
        left * left
    }

    /// What the finished picture is multiplied by where it is `dark` (0 by day, 1 at night).
    pub fn brightness(&self, dark: f32) -> f32 {
        1.0 + NIGHT_LIFT * dark.clamp(0.0, 1.0) + self.settle().1 * self.burst()
    }

    /// The share of the camera's field of view it shows.
    pub fn view(&self) -> f32 {
        if !self.won {
            return 1.0;
        }
        let on = (self.age / PUSH.1).clamp(0.0, 1.0);
        1.0 - PUSH.0 * (1.0 - (1.0 - on) * (1.0 - on))
    }

    /// The flash of a camera at `eye` that looks along `forward`. By day it would not be seen.
    pub fn light(&self, eye: Vec3, forward: Vec3, dark: f32) -> Option<LocalLight> {
        let dark = dark.clamp(0.0, 1.0);
        let forward = forward.normalize_or_zero();
        if dark <= 0.0 || forward == Vec3::ZERO {
            return None;
        }
        let burst = match self.calm {
            true => 0.0,
            false => LIGHT.1 * self.burst(),
        };
        Some(LocalLight {
            position: (eye + Vec3::Z * OVER_LENS).to_array(),
            direction: forward.to_array(),
            range: REACH,
            outer_cos: CONE.0,
            inner_cos: CONE.1,
            color: (TINT * dark * (LIGHT.0 + burst)).to_array(),
            upper_plane: None,
            // It stands at the lens: what it cannot reach, the picture hardly shows.
            casts_shadow: false,
            shadow_exclude: None,
        })
    }
}

impl WorldScene {
    /// The photo page took its photo, or is done with it.
    pub(super) fn photo_moment_now(&mut self, moment: PhotoMoment) {
        match (moment, &mut self.photo_shot) {
            (PhotoMoment::Taken { won, calm }, Some(shot)) => shot.expose(Exposure::new(won, calm)),
            (PhotoMoment::Taken { .. }, None) => {}
            (PhotoMoment::Dismissed, _) => self.end_photo_shot(),
        }
    }

    /// Lights the photo that was taken, while the frozen world is refreshed. The next driven frame sets its own look again.
    pub(super) fn expose_photo(&mut self, renderer: &mut dyn RenderBackend) {
        let night = self.street_night(&self.lighting_options(renderer));
        let dark = night.max(RAIN_DARK * self.rain.intensity().clamp(0.0, 1.0));
        let taken = self.photo_shot.as_ref().and_then(|shot| Some((shot.exposure()?, shot.look, shot.sight()?)));
        let Some((exposure, look, (eye, forward))) = taken else { return };
        renderer.set_colour_look(ColourLook { brightness: exposure.brightness(dark), ..look });
        self.local_scratch.flash = exposure.light(eye, forward, dark);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(won: bool, calm: bool, age: f32) -> Exposure {
        Exposure { age, ..Exposure::new(won, calm) }
    }

    #[test]
    fn the_picture_is_overexposed_once_and_settles() {
        let by_day = |age| at(true, false, age).brightness(0.0);
        assert!(by_day(0.0) > 2.0 && by_day(0.3) < by_day(0.1));
        assert_eq!((by_day(0.8), by_day(20.0)), (1.0, 1.0), "the day's own picture");
        let night = at(true, false, 20.0).brightness(1.0);
        assert!(night > 1.2 && night < 1.5, "it stays a night: {night}");
        assert!(at(true, true, 0.0).brightness(0.0) < 1.3, "softer with fewer flashes");
    }

    #[test]
    fn the_flash_lights_a_night_and_not_a_day() {
        let light = |age, calm, dark| at(true, calm, age).light(Vec3::ZERO, Vec3::X, dark);
        assert!(light(0.0, false, 0.0).is_none());
        let (shutter, rest) = (light(0.0, false, 1.0).unwrap(), light(5.0, false, 1.0).unwrap());
        assert!(shutter.valid() && rest.valid() && shutter.color[0] > 2.0 * rest.color[0]);
        assert_eq!(light(0.0, true, 1.0).unwrap().color, rest.color, "no burst with fewer flashes");
        assert!(at(true, false, 0.0).light(Vec3::ZERO, Vec3::ZERO, 1.0).is_none());
    }

    #[test]
    fn only_the_picture_of_a_win_moves_in_and_then_it_stands() {
        assert_eq!(at(false, false, 5.0).view(), 1.0);
        let win = |age| at(true, false, age).view();
        assert!(win(0.0) == 1.0 && win(3.0) < 1.0 && win(3.0) > win(9.0));
        assert_eq!(win(9.0), win(60.0));
        let (mut won, mut trap) = (Exposure::new(true, false), Exposure::new(false, false));
        assert!(won.advance(2.0) && won.advance(0.1), "it still moves");
        assert!(trap.advance(2.0) && !trap.advance(0.1), "nothing changes any more");
        won.advance(9.0);
        assert!(!won.advance(0.1));
    }
}

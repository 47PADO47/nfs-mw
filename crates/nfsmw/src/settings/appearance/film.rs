//! The film effects of a look: grain, lens bend and colour fringes (docs/film-effects.md). All off by default.

use blackbox_gfx::FilmEffects;
use serde::{Deserialize, Serialize};

use crate::settings::{FrameGeneration, Settings};

/// The strengths as they are saved, each from 0 (off) to 1.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Film {
    pub grain: f32,
    pub lens: f32,
    pub fringe: f32,
}

impl Film {
    /// What the Cinematic shortcut sets: enough to notice, never in the way of driving.
    pub const CINEMATIC: Self = Self { grain: 0.3, lens: 0.35, fringe: 0.15 };

    pub fn is_on(self) -> bool {
        self != Self::default()
    }

    pub(super) fn sanitized(self) -> Self {
        let FilmEffects { grain, lens, fringe } = self.effects().sanitized();
        Self { grain, lens, fringe }
    }

    fn effects(self) -> FilmEffects {
        FilmEffects { grain: self.grain, lens: self.lens, fringe: self.fringe }
    }
}

impl Settings {
    /// What the renderer draws, and what the marks over the world follow. Frame generation moves pixels by the depth and
    /// motion of the straight picture, so with it the picture is not bent.
    pub fn film_effects(&self) -> FilmEffects {
        let film = self.appearance.film.effects().sanitized();
        match self.frame_generation == FrameGeneration::default() {
            true => film,
            false => FilmEffects { lens: 0.0, fringe: 0.0, ..film },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Partial;
    use crate::settings::appearance::Appearance;

    fn settings() -> Settings {
        Settings::from(Partial::default())
    }

    #[test]
    fn everything_is_off_until_the_player_turns_it_on() {
        assert!(!settings().appearance.film.is_on());
        assert!(!crate::settings::look::standard().appearance.film.is_on(), "a new profile has none either");
        assert!(!settings().graphics().post.film.any());
    }

    #[test]
    fn strengths_are_saved_and_a_profile_without_them_has_none() {
        let mut settings = settings();
        settings.appearance.film = Film { grain: 0.4, lens: 7.0, fringe: f32::NAN };
        let stored = settings.appearance.value().unwrap();
        let loaded = Appearance::read(&stored, "film round trip").unwrap();
        assert_eq!(loaded.film, Film { grain: 0.4, lens: 1.0, fringe: 0.0 });
        let old = Appearance::read(&toml::from_str("version=1").unwrap(), "older profile").unwrap();
        assert!(!old.film.is_on());
    }

    #[test]
    fn frame_generation_keeps_the_grain_and_drops_the_bend() {
        let mut settings = settings();
        settings.appearance.film = Film::CINEMATIC;
        assert_eq!(settings.film_effects().lens, Film::CINEMATIC.lens);
        settings.frame_generation = FrameGeneration(1);
        let film = settings.film_effects();
        assert_eq!((film.grain, film.lens, film.fringe), (Film::CINEMATIC.grain, 0.0, 0.0));
    }
}

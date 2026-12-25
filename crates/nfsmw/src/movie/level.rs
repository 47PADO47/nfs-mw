//! The level each movie's sound plays at. The levels are fixed per movie: no volume option moves them but this
//! rewrite's master volume. Spec: `docs/specs/stream-levels.md`, section 6.

/// Full level.
const FULL: u8 = 127;

/// The movies that have a level of their own, by the start of their file name, on a scale of 0 to [`FULL`].
const LEVELS: [(&str, u8); 11] = [
    ("attract_movie", 90),
    ("drag_tutorial", 85),
    ("sprint_tutorial", 85),
    ("tollbooth_tutorial", 85),
    ("bounty_tutorial", 85),
    ("pursuit_tutorial", 85),
    ("speedtrap_tutorial", 85),
    ("ealogo", 80),
    ("intro_movie", 75),
    ("psa", 75),
    // The rivals' introductions, 01 to 15.
    ("blacklist_", 65),
];

/// The linear gain of the sound of the movie file `file` (`blacklist_15_english_ntsc.vp6`). The story's cutscenes and
/// movies the game does not know play at full level.
pub(super) fn gain(file: &str) -> f32 {
    let file = file.to_ascii_lowercase();
    let level = LEVELS.iter().find(|(name, _)| file.starts_with(name)).map_or(FULL, |&(_, level)| level);
    f32::from(level) / f32::from(FULL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_movie_has_its_level() {
        let level = |file: &str| (gain(file) * 127.0).round() as u32;
        assert_eq!(level("ealogo_english_ntsc.vp6"), 80);
        assert_eq!(level("PSA_English_NTSC.vp6"), 75);
        assert_eq!(level("attract_movie_english_ntsc.vp6"), 90);
        assert_eq!(level("bounty_tutorial_english_ntsc.vp6"), 85);
        assert_eq!(level("blacklist_01_english_ntsc.vp6"), 65);
        assert_eq!(level("blacklist_15_german_pal.vp6"), 65);
        assert_eq!(level("storyfmv_rap30_english_ntsc.vp6"), 127);
        assert_eq!(level("a_mods_own_movie.vp6"), 127);
    }
}

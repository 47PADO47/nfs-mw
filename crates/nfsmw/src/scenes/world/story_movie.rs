//! The movies the world plays over its view: a race's intro and outro movies and its tutorials (`docs/specs/story-flow.md`
//! section 1.1; `docs/specs/story-flow-2.md` F-01 to F-03). A movie plays full screen while the world stands still, with
//! its sound and subtitles. The console's `movie` plays one for a test.

use game_install::GameDir;

use super::WorldScene;
use crate::input::{Action, ActionState};
use crate::movie::{MoviePlayback, show_subtitles};
use crate::viewer::{Clip, Fit, Fullscreen};

const USAGE: &str = "usage: movie <name> | movie stop";

/// The movie the world is playing, if any, how it ended, and the tutorials seen.
#[derive(Default)]
pub struct StoryMovie {
    playing: Option<MoviePlayback>,
    /// The movie ended or was stopped, and the race that waits for it has not taken that yet.
    ended: bool,
    /// The movie ended in this frame: the world has not made the picture of what follows yet.
    cut: bool,
    /// The window was covered last frame, by a movie's picture or by black.
    covered: bool,
    /// The tutorial bits already set: a tutorial plays once (`story-flow-2.md` F-03). The career's own flags are what a save
    /// keeps (`race/intro.rs`).
    tutorials: u32,
}

impl StoryMovie {
    /// Opens the movie `name` in `dir` (a name or part of one) and plays it from its start. Refused while one plays.
    pub fn play(&mut self, dir: &GameDir, name: &str) -> Result<(), String> {
        if self.playing.is_some() {
            return Err("a movie is playing; stop it first".into());
        }
        let movie = MoviePlayback::open(dir, name, 0.0).map_err(|e| format!("{e:#}"))?;
        crate::parity::career_trace::record("movie_start", serde_json::json!({"movie": name, "player": "world"}));
        self.ended = false;
        self.playing = Some(movie);
        Ok(())
    }

    /// Whether a movie plays. The world stands still while one does.
    pub fn is_playing(&self) -> bool {
        self.playing.is_some()
    }

    /// Plays `dt` seconds of real time. `skip` ends the movie at once. The movie is over when it has run out or was
    /// skipped; the world takes that with [`StoryMovie::take_finished`].
    pub fn update(&mut self, skip: bool, dt: f32) {
        self.cut = false;
        let Some(movie) = self.playing.as_mut() else { return };
        if skip {
            movie.skip();
        }
        if !movie.finished() {
            movie.advance(dt);
        }
        if movie.finished() {
            self.playing = None;
            self.ended = true;
            self.cut = true;
            let how = if skip { "skipped" } else { "finished" };
            crate::parity::career_trace::record("movie_end", serde_json::json!({"player": "world", "how": how}));
        }
    }

    /// Ends the movie now. Returns whether one played.
    pub fn stop(&mut self) -> bool {
        let was = self.playing.take().is_some();
        self.ended |= was;
        self.cut |= was;
        if was {
            crate::parity::career_trace::record("movie_end", serde_json::json!({"player": "world", "how": "stopped"}));
        }
        was
    }

    /// Whether a movie ended since this was last asked, and then only once.
    pub fn take_finished(&mut self) -> bool {
        std::mem::take(&mut self.ended)
    }

    /// The picture to show over the window this frame: the movie's, or black while there is nothing to show yet, so the
    /// world never flashes through between a movie and a scene: before a movie's first picture, in the frame a movie
    /// ends, and while the scene after it is still being read (`scene_loads`).
    pub fn picture(&mut self, scene_loads: bool) -> Option<Fullscreen> {
        let playing = self.playing.is_some();
        let picture = self.playing.as_mut().and_then(MoviePlayback::picture);
        let black = playing || self.cut || scene_loads;
        let shown = picture.or_else(|| black.then(black_picture));
        self.covered = shown.is_some();
        shown
    }

    /// The sound of the movie, once: the caller plays it.
    pub fn take_clip(&mut self) -> Option<Clip> {
        self.playing.as_mut()?.take_clip()
    }

    /// The subtitle lines up now (see [`MoviePlayback::subtitle_lines`]).
    pub fn subtitle_lines(&self) -> (Option<&str>, Option<&str>) {
        self.playing.as_ref().map_or((None, None), |movie| movie.subtitle_lines())
    }

    /// The tutorial bits already set.
    pub fn tutorials_seen(&self) -> u32 {
        self.tutorials
    }

    /// Sets a tutorial's bit: it has played.
    pub fn note_tutorial(&mut self, bit: u32) {
        self.tutorials |= bit;
    }
}

/// One black pixel over the whole window.
fn black_picture() -> Fullscreen {
    Fullscreen { size: [1, 1], view: [0.0, 0.0, 1.0, 1.0], fit: Fit::Fill, rgba: Some(vec![0, 0, 0, 255]) }
}

impl WorldScene {
    /// Ask about this update's cover before the audio mix, without taking the next movie frame.
    pub(super) fn story_audio_covered(&self) -> bool {
        self.story_movie.cut
            || self.race_is_staging()
            || self.race.as_ref().is_some_and(|session| session.stage.waiting_for_picture())
            || self.nis.is_loading()
            || (self.nis.is_playing() && self.nis.screen().black_alpha() >= 1.0)
            || (self.screen_fade_up() && self.screen_fade.alpha() >= 1.0)
    }

    /// What covers the window this frame: a movie, or black while a scene is read, as the original's loading panel is.
    pub(in crate::scenes::world) fn story_picture(&mut self) -> Option<Fullscreen> {
        let scene_loads =
            self.nis.is_loading() || self.race.as_ref().is_some_and(|session| session.stage.waiting_for_picture());
        self.story_movie.picture(scene_loads)
    }

    /// Plays the movie `name` over the world. Refused while one plays.
    pub(in crate::scenes::world) fn play_story_movie(&mut self, name: &str) -> Result<(), String> {
        self.story_movie.play(&self.dir, name)
    }

    /// Stops the movie that plays. Returns whether one did.
    pub(in crate::scenes::world) fn stop_story_movie(&mut self) -> bool {
        self.story_movie.stop()
    }

    /// Reads the skip and plays the movie on real frame time. Runs before the world reads the frame's input, so the
    /// world can freeze while a movie plays.
    pub(in crate::scenes::world) fn update_story_movie(&mut self, input: &ActionState, dt: f32) {
        let skip = input.just_pressed(Action::MenuAccept)
            || input.just_pressed(Action::MenuStart)
            || crate::parity::career_trace::skip_cinematics();
        // The NIS frame capture looks at the scenes only: the story movies before them are passed over.
        let skip = skip || (crate::parity::nis_capture::enabled() && self.story_movie.is_playing());
        self.story_movie.update(skip, dt);
    }

    /// Draws the subtitles of the movie that plays.
    pub(in crate::scenes::world) fn show_story_movie(&self, ctx: &egui::Context) {
        if !self.subtitles_up() {
            return;
        }
        show_subtitles(ctx, self.story_movie.subtitle_lines());
    }

    /// Whether the movie that plays has a subtitle line up.
    pub(in crate::scenes::world) fn subtitles_up(&self) -> bool {
        let (first, second) = self.story_movie.subtitle_lines();
        first.is_some() || second.is_some()
    }
}

/// Runs `movie ...` in the world: `movie <name>` plays a movie, `movie stop` ends it.
pub(in crate::scenes::world) fn movie_command(world: &mut WorldScene, args: &[&str]) -> Result<String, String> {
    match args {
        ["stop"] => match world.stop_story_movie() {
            true => Ok("the movie is stopped".into()),
            false => Err("no movie is playing".into()),
        },
        [name] => {
            world.play_story_movie(name)?;
            Ok(format!("playing movie {name}"))
        }
        _ => Err(USAGE.into()),
    }
}

#[cfg(test)]
#[path = "story_movie_tests.rs"]
mod tests;

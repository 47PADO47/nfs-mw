//! The sounds a scene owns follow the scene: a scene that leaves the window takes them along, and a movie's sound
//! stops with its movie, also when the movie was skipped or stopped while the scene stays (the world's story movies).
use super::{Audio, pcm, streams, volume};
use crate::viewer::Scene;
use kira::{
    Tween,
    sound::{
        PlaybackState,
        static_sound::{StaticSoundData, StaticSoundHandle},
    },
};

impl Audio {
    /// Plays a scene's soundtrack (a movie's sound), in place of the one playing. No volume group moves it: a movie has
    /// its own level (`docs/specs/stream-levels.md`, section 6).
    pub fn play_music(&mut self, data: StaticSoundData) -> Result<(), String> {
        self.stop_music("replaced");
        let seconds = data.duration().as_secs_f64();
        let handle = self.output()?.movie.play(data).map_err(|e| e.to_string())?;
        self.track_movie(handle, seconds);
        Ok(())
    }

    pub(super) fn track_movie(&mut self, handle: StaticSoundHandle, seconds: f64) {
        let instance = self.trace.instance();
        self.trace_stream(streams::Event::Start, streams::Kind::Movie, instance, &format!("seconds={seconds:.3}"));
        self.music = Some((handle, instance));
    }

    /// Stops the soundtrack, if one is playing; `reason` goes to the audio trace.
    pub fn stop_music(&mut self, reason: &str) {
        #[cfg(windows)]
        {
            if let Some(active) = self.surround.take() {
                active.store(false, std::sync::atomic::Ordering::Release);
            }
        }
        let Some((mut handle, instance)) = self.music.take() else { return };
        let event = match handle.state() {
            PlaybackState::Stopped => streams::Event::End,
            _ => streams::Event::Stop,
        };
        let mut fade = Tween::default();
        if self.race_paused {
            fade.duration = std::time::Duration::ZERO;
        }
        handle.stop(fade);
        self.trace_stream(event, streams::Kind::Movie, instance, reason);
    }

    /// Stops everything the last scene started when the host's scene-change count `changes` moved on since the last
    /// call. Returns whether it did.
    pub(crate) fn follow_scene_change(&mut self, changes: u32) -> bool {
        if self.scene_seen == changes {
            return false;
        }
        self.scene_seen = changes;
        self.trace.note("scene_change", &changes.to_string());
        self.drive_car(None, 0.0);
        self.drive_second_car(None, 0.0);
        self.stop_music("scene changed");
        self.stop_traffic();
        self.stop_explosion();
        self.stop_world_effect_audio();
        // The moment stream's other voices: a thunder clap or a breaker sting playing at the change.
        self.stop_thunder_voice();
        self.stop_breaker_moment_voice();
        self.stop_moment_stream();
        self.stop_nis("scene changed");
        self.stop_police_radio();
        true
    }

    /// Plays the sound the scene hands over (a movie's), and stops the sound of a movie that is over: run out, skipped
    /// or stopped while its scene stays in the window.
    pub(crate) fn follow_clip(&mut self, scene: &mut dyn Scene) {
        if let Some(clip) = scene.take_clip() {
            let data = pcm::sound(&clip.pcm).volume(volume::decibels(clip.gain));
            #[cfg(windows)]
            let result = self.play_clip(data, clip.surround, clip.gain);
            #[cfg(not(windows))]
            let result = self.play_music(data);
            if let Err(e) = result {
                log::warn!("the scene's sound: {e}");
            }
        }
        if self.music.is_some() && !scene.clip_playing() {
            self.stop_music("movie over");
        }
    }
}

#[cfg(test)]
#[path = "scene_sound_tests.rs"]
mod tests;

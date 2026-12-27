//! Gameplay pause holds the tracks without blocking the menu. See docs/specs/gameplay-pause.md.

use kira::{Tween, track::TrackHandle};

use super::Audio;

pub(super) fn hold(track: &mut TrackHandle, paused: bool) {
    match paused {
        // Do not consume a fade-out's worth of playback on every pause.
        true => track.pause(Tween { duration: std::time::Duration::ZERO, ..Tween::default() }),
        false => track.resume(Tween::default()),
    }
}

impl Audio {
    pub(super) fn streams_paused(&self) -> bool {
        self.race_paused || self.photo == Some(true)
    }

    fn update_stream_pause(&mut self, was_paused: bool) {
        let paused = self.streams_paused();
        if paused == was_paused {
            return;
        }
        if let Some(out) = self.output.as_mut() {
            hold(&mut out.music, paused);
            hold(&mut out.radio, paused);
        }
        self.speech.set_paused(paused);
        self.nis.set_paused(paused);
    }

    #[cfg(test)]
    pub(super) fn set_presentation_mix(&mut self, photo: Option<bool>, movie: bool) {
        self.set_scene_mix(photo, movie, false);
    }

    /// The movie ends at the cut. The driving mix waits for the incoming picture.
    pub(super) fn set_scene_mix(&mut self, photo: Option<bool>, movie: bool, covered: bool) {
        let mute = photo == Some(true) || movie || covered;
        if (photo, movie, mute) == (self.photo, self.movie_active, self.world_muted) {
            return;
        }
        let was_paused = self.streams_paused();
        self.photo = photo;
        self.movie_active = movie;
        if self.world_muted != mute && !self.race_paused {
            self.hold_driving_tracks(mute);
        }
        self.world_muted = mute;
        self.update_stream_pause(was_paused);
        self.set_world_levels();
        let phase = match (photo, movie) {
            (_, true) => "movie",
            (Some(false), false) => "photo_fade",
            (Some(true), false) => "photo",
            (None, false) if covered => "covered",
            (None, false) => "resume",
        };
        self.trace.note("presentation_mix", phase);
    }

    fn hold_driving_tracks(&mut self, hold_audio: bool) {
        if let Some(out) = self.output.as_mut() {
            hold(&mut out.engine, hold_audio);
            hold(&mut out.world, hold_audio);
        }
    }

    pub(super) fn set_race_paused(&mut self, paused: bool) {
        if self.race_paused == paused {
            return;
        }
        let was_paused = self.streams_paused();
        self.race_paused = paused;
        if let Some(out) = self.output.as_mut() {
            hold(&mut out.movie, paused);
        }
        self.update_stream_pause(was_paused);
        if let Some(out) = self.output.as_mut() {
            hold(&mut out.hud, paused);
        }
        if !self.world_muted {
            self.hold_driving_tracks(paused);
        }
        self.trace.note("gameplay_audio", if paused { "pause" } else { "resume" });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Group;
    use game_install::GameDir;
    use kira::sound::static_sound::StaticSoundData;

    fn tone() -> StaticSoundData {
        StaticSoundData {
            sample_rate: 48_000,
            frames: vec![kira::Frame::from_mono(0.1); 96_000].into(),
            settings: Default::default(),
            slice: None,
        }
    }

    fn peak(audio: &mut Audio) -> f32 {
        audio.render_replay(2048).iter().copied().map(f32::abs).fold(0.0, f32::max)
    }

    #[test]
    fn photo_and_manual_pause_release_the_streams_only_after_both_clear() {
        let path = std::env::temp_dir().join(format!("nfsmw-photo-audio-{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        let mut audio = Audio::replay(GameDir::open(&path).unwrap(), 48_000);
        let _ = std::fs::remove_dir(&path);
        let streams = [Group::Music, Group::Radio].map(|group| audio.play(group, tone()).unwrap());
        let scene = audio.play(Group::Sfx, tone()).unwrap();
        audio.nis.set_voice(scene);
        for photo_first in [true, false] {
            audio.set_presentation_mix(Some(false), false);
            audio.render_replay(4096);
            assert!(peak(&mut audio) > 0.1);
            audio.set_presentation_mix(Some(true), false);
            audio.render_replay(4096);
            assert!(peak(&mut audio) < 1e-5);
            let held = streams.each_ref().map(|voice| voice.position());
            audio.set_race_paused(true);
            if photo_first {
                audio.set_presentation_mix(None, false);
            }
            if !photo_first {
                audio.set_race_paused(false);
            }
            audio.render_replay(4096);
            assert!(peak(&mut audio) < 1e-5);
            assert_eq!(held, streams.each_ref().map(|voice| voice.position()));
            audio.set_presentation_mix(None, false);
            audio.set_race_paused(false);
            audio.render_replay(4096);
            assert!(peak(&mut audio) > 0.1);
        }
    }

    #[test]
    fn pause_holds_gameplay_playheads_and_keeps_menu_feedback_audible() {
        let path = std::env::temp_dir().join(format!("nfsmw-pause-audio-{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        let mut audio = Audio::replay(GameDir::open(&path).unwrap(), 48_000);
        let _ = std::fs::remove_dir(&path);
        let game =
            [Group::Engine, Group::World, Group::Music, Group::Hud].map(|group| audio.play(group, tone()).unwrap());
        let scene = audio.play(Group::Sfx, tone()).unwrap();
        audio.nis.set_voice(scene);
        audio.render_replay(4096);
        assert!(peak(&mut audio) > 0.1);
        for _ in 0..2 {
            audio.set_race_paused(true);
            audio.render_replay(4096);
            audio.set_race_paused(true);
            // Kira publishes positions at the next callback after the fade.
            assert!(peak(&mut audio) < 1e-5);
            let held = game.each_ref().map(|voice| voice.position());
            let mut menu = audio.play(Group::Sfx, tone()).unwrap();
            audio.render_replay(2048);
            assert!(peak(&mut audio) > 0.01);
            menu.stop(Tween::default());
            audio.render_replay(4096);
            assert_eq!(held, game.each_ref().map(|voice| voice.position()));
            audio.set_race_paused(false);
            audio.render_replay(4096);
            assert!(peak(&mut audio) > 0.1);
            assert!(game.iter().zip(held).all(|(voice, at)| voice.position() > at));
        }
    }
}

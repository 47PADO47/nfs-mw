//! Gameplay pause holds the tracks without blocking the menu. See docs/specs/frontend-audio.md.

use kira::{Tween, track::TrackHandle};

use super::Audio;

pub(super) fn hold(track: &mut TrackHandle, paused: bool) {
    match paused {
        true => track.pause(Tween::default()),
        false => track.resume(Tween::default()),
    }
}

impl Audio {
    pub(super) fn set_race_paused(&mut self, paused: bool) {
        if self.race_paused == paused {
            return;
        }
        self.race_paused = paused;
        if let Some(out) = self.output.as_mut() {
            for track in [&mut out.engine, &mut out.world, &mut out.music, &mut out.hud, &mut out.radio] {
                hold(track, paused);
            }
        }
        self.speech.set_paused(paused);
        self.nis.set_paused(paused);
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

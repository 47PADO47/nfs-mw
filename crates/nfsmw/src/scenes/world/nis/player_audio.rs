//! What the playing scene asks of the audio plugin: its voice, and the countdown that goes on after a race's start scene.

use super::NisPlayer;
use crate::audio::nis::NisAudioRequest;

impl NisPlayer {
    /// The audio request of the playing scene: its name, while it plays. `None` when no scene plays, or when it
    /// still waits for the city.
    pub fn audio_request(&self) -> Option<&NisAudioRequest> {
        let playing = self.play.as_ref().filter(|playing| !playing.city.is_waiting());
        playing.map(|playing| &playing.audio).or(self.countdown_audio.as_ref())
    }

    /// Restarts and unavailable intros use the installed countdown-only take.
    pub fn begin_countdown_audio(&mut self, scene: &str) {
        let scene =
            self.countdown_audio.as_ref().and_then(|request| request.scene.clone()).unwrap_or_else(|| scene.to_owned());
        self.audio_serial = self.audio_serial.wrapping_add(1);
        self.countdown_audio = Some(NisAudioRequest { scene: Some(scene), countdown: true, serial: self.audio_serial });
    }

    pub fn end_countdown_audio(&mut self) {
        self.countdown_audio = None;
    }

    /// Records whether the playing scene's voice plays, as the audio plugin reports it each frame. A voice that stops
    /// before the scene ends is logged.
    pub fn note_voice(&mut self, playing: bool) {
        let Some(scene) = self.play.as_mut() else { return };
        if scene.voice && !playing {
            log::debug!("NIS {}: the voice stopped at {:.1} s", scene.name, scene.run.elapsed());
        }
        scene.voice = playing;
    }
}

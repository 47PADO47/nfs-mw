//! The burst of static before and after a police radio line. Spec: `docs/specs/ai-pursuit-speech-world.md`, section 5.

use nfsmw_data::sound::{Stitch, StitchPiece, static_stitches};

use super::aems::{EffectModule, EffectSampler};
use super::speech::random::Rng;
use super::{Audio, Group};
use crate::parity::seed::Stream;

pub(super) const BANK: &str = "IG_GLOBAL/Stitch_Static_MB.abk";
const CLASS: &str = "AEMS_StichStatic";
/// The stitch family, which the module takes as its first word.
const FAMILY: i32 = 2;

/// Which end of a line the static belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Chirp {
    Before,
    After,
}

impl Chirp {
    /// The stitch to play: one of six before a line; after it one of four in a third of the cases, else one of fifteen.
    fn pick(self, rng: &mut Rng) -> usize {
        match self {
            Chirp::Before => 4 + rng.below(6),
            Chirp::After if rng.next_f32() > 0.67 => rng.below(4),
            Chirp::After => 7 + rng.below(15),
        }
    }
}

struct Piece {
    module: EffectModule,
    data: StitchPiece,
    volume: i32,
    pitch: i32,
}

impl Piece {
    fn load(audio: &mut Audio, data: StitchPiece, rng: &mut Rng) -> Result<Self, String> {
        let varied = |base: i32, range: u16, rng: &mut Rng| base - (rng.next_f32() * f32::from(range)) as i32;
        let volume = varied((data.volume * 32767.0) as i32, data.random_volume, rng).max(0);
        let pitch = varied(i32::from(data.pitch), data.random_pitch.unsigned_abs(), rng).clamp(0, 8192);
        let module = EffectModule::load(audio, BANK, CLASS, rng.next_seed() as u32)?;
        Ok(Self { module, data, volume, pitch })
    }

    fn params(&self, level: f32) -> [i32; 10] {
        [
            FAMILY,
            i32::from(self.data.sample),
            (self.volume as f32 * level) as i32,
            self.pitch,
            i32::from(self.data.azimuth),
            i32::from(self.data.offset),
            32767,
            0,
            25000,
            0,
        ]
    }
}

#[derive(Default)]
pub(super) struct Slot {
    /// Read from the install on the first use.
    stitches: Option<Vec<Stitch>>,
    rng: Option<Rng>,
    /// The static that sounds; a new one waits for nothing and is left out while this plays.
    pieces: Vec<Piece>,
}

impl Slot {
    fn start(&mut self, audio: &mut Audio, chirp: Chirp) -> Result<(), String> {
        if self.stitches.is_none() {
            let bytes = nfsmw_data::shared::ingame_b(&audio.dir).map_err(|e| format!("{e:#}"));
            self.stitches = Some(bytes.as_ref().map(|bytes| static_stitches(bytes)).unwrap_or_default());
            bytes?;
        }
        let rng = self.rng.get_or_insert_with(|| Rng::for_run(Stream::SpeechEvents));
        let index = chirp.pick(rng);
        let Some(stitch) = self.stitches.as_ref().and_then(|all| all.get(index)) else { return Ok(()) };
        for &data in &stitch.pieces {
            self.pieces.push(Piece::load(audio, data, rng)?);
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn sounding(&self) -> bool {
        !self.pieces.is_empty()
    }
}

impl Audio {
    /// Starts the static `chirp` asks for, unless one still sounds, and advances the one that does.
    pub(super) fn update_radio_static(&mut self, chirp: Option<Chirp>, dt: f32) {
        let mut slot = std::mem::take(&mut self.radio_static);
        if let Some(chirp) = chirp.filter(|_| slot.pieces.is_empty())
            && let Err(error) = slot.start(self, chirp)
        {
            slot.pieces.clear();
            log::warn!("no radio static: {error}");
        }
        let level = self.stream_levels.radio_static();
        slot.pieces.retain_mut(|piece| {
            let params = piece.params(level);
            piece.module.update(&mut EffectSampler(self, Group::Radio), dt, &params) && !piece.module.finished()
        });
        self.radio_static = slot;
    }

    pub(super) fn stop_radio_static(&mut self) {
        self.radio_static.pieces.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_install::GameDir;

    #[test]
    fn the_static_before_a_line_and_after_it_come_from_their_own_stitches() {
        let mut rng = Rng::new(7);
        let before: Vec<usize> = (0..2000).map(|_| Chirp::Before.pick(&mut rng)).collect();
        assert!((4..10).all(|id| before.contains(&id)) && before.iter().all(|id| (4..10).contains(id)));
        let after: Vec<usize> = (0..6000).map(|_| Chirp::After.pick(&mut rng)).collect();
        assert!((0..4).chain(7..22).all(|id| after.contains(&id)));
        assert!(after.iter().all(|id| (0..4).contains(id) || (7..22).contains(id)));
        let short = after.iter().filter(|&&id| id < 4).count() as f32 / after.len() as f32;
        assert!((0.29..0.37).contains(&short), "a third of the time, got {short}");
    }

    #[test]
    #[ignore = "needs the game (set NFSMW_GAME_DIR)"]
    fn the_installed_static_sounds_ends_and_follows_the_speech_volume() {
        let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
        let mut audio = Audio::replay(dir, 48_000);
        audio.update_stream_levels(false, Default::default(), 1.0 / 60.0);
        let mut peak = |volume: f32| {
            audio.set_speech_volume(volume);
            audio.render_replay(4800);
            audio.update_radio_static(Some(Chirp::Before), 1.0 / 60.0);
            assert!(audio.radio_static.sounding());
            let mut peak = 0.0_f32;
            for _ in 0..240 {
                peak = audio.render_replay(800).iter().fold(peak, |peak, s| peak.max(s.abs()));
                audio.update_radio_static(None, 1.0 / 60.0);
            }
            assert!(!audio.radio_static.sounding(), "the static ends by itself");
            peak
        };
        let loud = peak(1.0);
        assert!(loud > 0.01, "audible, got {loud}");
        assert_eq!(peak(0.0), 0.0, "the speech volume silences it");
    }
}

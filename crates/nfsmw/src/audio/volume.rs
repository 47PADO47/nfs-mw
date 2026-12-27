//! Volume groups and the amplitude to decibel conversion.

use blackbox_mixmap::{InputKey, Mixer, UNITY, curve, db_from_q15, q15_from_db};
use kira::{Decibels, Tween};

/// State 0 controller 0, in map order. See docs/specs/stream-levels.md §4.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Options([i32; 6]);

impl Options {
    pub(super) fn new(volumes: Volumes, music: [f32; 2], speech: f32) -> Self {
        // The stored fractions and reciprocal are single precision. The PC
        // keeps the products in extended precision until integer truncation.
        let master = f64::from(volumes.master.clamp(0.0, 1.0));
        let shape = curve(1, (master * f64::from(UNITY)) as i32);
        let factor = f64::from(shape) * f64::from(1.0 / UNITY as f32);
        let input = |value: f32| {
            let category = f64::from(value.clamp(0.0, 1.0));
            ((1.0 - category * master * factor) * f64::from(UNITY)) as i32
        };
        Self([music[0], music[1], speech, volumes.sfx, volumes.engine, volumes.engine].map(input))
    }

    pub(super) fn publish(self, mixer: &mut Mixer) {
        for (index, value) in self.0.into_iter().enumerate() {
            mixer.set_input(InputKey::controller(0, 0, 0, index as u8), value);
        }
    }

    // Shape 8 with a full attenuation swing. Keep the Q15 multiply before
    // conversion even for the short menu cues that bypass the graph.
    fn control_db(self, index: usize) -> i32 {
        db_from_q15(UNITY - ((self.0[index] * UNITY) >> 15))
    }

    pub(super) fn effects_db(self) -> i32 {
        self.control_db(3)
    }

    /// Unmapped voices have no authored channel base. Preserve unity at full.
    pub(super) fn relative(self, group: Group) -> f32 {
        let slot = match group {
            Group::Engine => 5,
            Group::Radio => 2,
            Group::Sfx | Group::World => 3,
            _ => unreachable!("only unmapped effects, engines and speech use this control"),
        };
        q15_from_db(self.control_db(slot)) as f32 / q15_from_db(db_from_q15(UNITY)) as f32
    }
}

impl super::Audio {
    pub fn volumes(&self) -> Volumes {
        self.volumes
    }

    pub fn set_volumes(&mut self, volumes: Volumes) {
        self.volumes = volumes;
        self.music_options = [volumes.music; 2];
        self.apply_volumes();
    }

    pub(super) fn apply_volumes(&mut self) {
        let options = self.options();
        let v = self.volumes;
        let Some(out) = self.output.as_mut() else { return };
        let tween = Tween::default();
        // The map includes master. Keep a hard mute for tails and retained voices.
        out.manager.volume(decibels(if v.master > 0.0 { 1.0 } else { 0.0 }), tween);
        out.movie.set_volume(decibels(v.master), tween);
        out.hud.set_volume(decibels(v.hud_gain()), tween);
        out.wet.hud(v.hud_gain());
        let music = if self.stream_levels.active() { 1.0 } else { v.master * v.music };
        out.music.set_volume(decibels(music), tween);
        let sfx = options.relative(Group::Sfx);
        let engine = options.relative(Group::Engine);
        out.plain.sfx.set_volume(decibels(sfx), tween);
        let fallback = self.stream_levels.unavailable();
        out.plain.world.set_volume(decibels(if fallback { 1.0 } else { sfx }), tween);
        out.plain.engine.set_volume(decibels(if fallback { 1.0 } else { engine }), tween);
        self.apply_speech_volume();
        self.set_world_levels();
    }

    pub(super) fn set_world_levels(&mut self) {
        let gain = if self.world_muted { 0.0 } else { self.stream_levels.world_gain() };
        let (world, engine) = if self.stream_levels.unavailable() {
            let options = self.options();
            (gain * options.relative(Group::World), gain * options.relative(Group::Engine))
        } else {
            (gain, gain)
        };
        let Some(out) = self.output.as_mut() else { return };
        out.world.set_volume(decibels(world), Tween::default());
        out.engine.set_volume(decibels(engine), Tween::default());
        out.wet.world_levels(engine, world);
    }

    pub(super) fn options(&self) -> Options {
        Options::new(self.volumes, self.music_options, self.speech.volume())
    }
}

/// Which mixer group a sound plays in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Sfx,
    World,
    /// The songs and the pursuit music have tracks of their own inside this group, and movies play outside the groups, so
    /// only the tests play straight into it.
    #[cfg_attr(not(test), expect(dead_code))]
    Music,
    Engine,
    /// The HUD's own cues (`hud/notify`): `[custom_hud] hud_volume`.
    Hud,
    /// The static of the police radio: the speech volume, which is not one of [`Volumes`].
    Radio,
}

/// Slider positions, 0 (silent) to 1 (full).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Volumes {
    pub master: f32,
    pub music: f32,
    pub sfx: f32,
    pub engine: f32,
    pub hud: f32,
}

impl Default for Volumes {
    fn default() -> Self {
        Self { master: 1.0, music: 0.8, sfx: 1.0, engine: 1.0, hud: crate::settings::hud::DEFAULT_HUD_VOLUME }
    }
}

impl Volumes {
    /// The custom HUD is independent of the installed mixer map.
    fn hud_gain(self) -> f32 {
        self.master * self.hud
    }
}

/// A linear amplitude as decibels (silence at and below 0.001, which is -60 dB).
pub fn decibels(amplitude: f32) -> Decibels {
    if amplitude.is_nan() || amplitude <= 0.001 {
        return Decibels::SILENCE;
    }
    Decibels(20.0 * amplitude.min(4.0).log10())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pc_controller_order_and_truncation() {
        let full = Volumes::default();
        assert_eq!(Options::new(full, [0.8; 2], 1.0).0, [6554, 6554, 1, 1, 1, 1]);
        let mixed = Volumes { master: 0.55, sfx: 0.38, engine: 0.42, ..full };
        assert_eq!(Options::new(mixed, [0.54, 0.73], 0.64).0, [25376, 22776, 24008, 27566, 27019, 27019]);
        for (master, sfx, input, db) in [
            (0., 1., UNITY, -8429),
            (1., 0., UNITY, -8429),
            (0.5, 0.5, 26984, -1507),
            (0.5, 1., 21201, -906),
            (1., 0.5, 16384, -602),
            (1., 1., 1, -1),
        ] {
            let options = Options::new(Volumes { master, sfx, ..full }, [1.; 2], 1.);
            assert_eq!((options.0[3], options.effects_db()), (input, db));
        }
    }

    #[test]
    fn pc_engine_control_over_all_integer_positions() {
        let mut sum = 0u64;
        for m in 0..=100 {
            for c in 0..=100 {
                let v = Volumes { master: m as f32 / 100., engine: c as f32 / 100., ..Volumes::default() };
                let db = Options::new(v, [1.; 2], 1.).control_db(5);
                // PC reference for the isolated -4 dB engine base, other terms neutral.
                sum = sum.wrapping_mul(65599).wrapping_add(q15_from_db(db - 400) as u64);
            }
        }
        assert_eq!(sum, 0x256b5442a5beacab);
    }

    #[test]
    fn amplitude_to_decibels() {
        assert_eq!(decibels(1.0), Decibels(0.0));
        assert!((decibels(0.5).0 + 6.0206).abs() < 1e-3);
        assert_eq!(decibels(0.0), Decibels::SILENCE);
        assert_eq!(decibels(f32::NAN), Decibels::SILENCE);
        assert_eq!(decibels(100.0), decibels(4.0));
    }

    #[test]
    fn the_hud_group_is_its_level_times_the_master() {
        let volumes = Volumes { master: 0.5, hud: 0.8, ..Volumes::default() };
        assert!((volumes.hud_gain() - 0.4).abs() < 1e-6);
        let silent = Volumes { master: 0.0, ..volumes };
        assert_eq!(silent.hud_gain(), 0.0, "the master silences the HUD too");
        let muted = Volumes { hud: 0.0, ..volumes };
        assert_eq!(muted.hud_gain(), 0.0);
        assert_eq!(Options::new(muted, [1.; 2], 1.), Options::new(volumes, [1.; 2], 1.));
    }
}

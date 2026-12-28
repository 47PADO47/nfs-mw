//! Decoded PCM as a `kira` sound.

use std::f32::consts::FRAC_1_SQRT_2;
use std::sync::Arc;

use ea_audio::Pcm;
use kira::Frame;
use kira::sound::static_sound::{StaticSoundData, StaticSoundSettings};

use super::stream_levels::MONO_CENTRE;

/// The frames of `pcm`: mono is duplicated, stereo kept and a surround stream folded down (`fold`).
pub fn frames(pcm: &Pcm) -> Vec<Frame> {
    let channels = usize::from(pcm.channels.max(1));
    let scale = 1.0 / 32768.0;
    pcm.samples.chunks_exact(channels).map(|c| fold(c) * scale).collect()
}

/// One frame of `channels` samples as a stereo pair, the way the game plays it on stereo output
/// (`docs/specs/stream-levels.md`): the side channels join their side in full, the centre and the bass channel go to
/// both sides at equal power. Six channels are left, centre, right, left rear, right rear, bass; four are the two
/// pairs. Any other count keeps its first two.
fn fold(channels: &[i16]) -> Frame {
    let at = |index: usize| f32::from(channels[index]);
    match channels.len() {
        1 => Frame::from_mono(at(0)),
        4 => Frame::new(at(0) + at(2), at(1) + at(3)),
        6 => {
            let both = (at(1) + at(5)) * FRAC_1_SQRT_2;
            Frame::new(at(0) + at(3) + both, at(2) + at(4) + both)
        }
        _ => Frame::new(at(0), at(1)),
    }
}

/// A recording of the streams (speech, cut-scene audio, moments), which play without a spatial voice: [`sound`], with a
/// mono one at equal power on both sides instead of at full level on each.
pub fn stream(pcm: &Pcm) -> StaticSoundData {
    let mut data = sound(pcm);
    if pcm.channels <= 1 {
        data.frames = data.frames.iter().map(|frame| *frame * MONO_CENTRE).collect();
    }
    data
}

/// A sound that plays `pcm` once, or loops its loop points when it has them.
pub fn sound(pcm: &Pcm) -> StaticSoundData {
    let mut settings = StaticSoundSettings::new();
    if let Some((start, end)) = pcm.loop_range {
        let rate = f64::from(pcm.sample_rate.max(1));
        settings = settings.loop_region(f64::from(start) / rate..f64::from(end) / rate);
    }
    StaticSoundData { sample_rate: pcm.sample_rate, frames: Arc::from(frames(pcm)), settings, slice: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcm(channels: u16, samples: Vec<i16>, loop_range: Option<(u32, u32)>) -> Pcm {
        Pcm { sample_rate: 1000, channels, samples, loop_range }
    }

    #[test]
    fn mono_is_duplicated_and_stereo_kept() {
        let mono = frames(&pcm(1, vec![16384, -16384], None));
        assert_eq!(mono, [Frame::new(0.5, 0.5), Frame::new(-0.5, -0.5)]);
        let stereo = frames(&pcm(2, vec![16384, -16384, 0, 8192], None));
        assert_eq!(stereo, [Frame::new(0.5, -0.5), Frame::new(0.0, 0.25)]);
    }

    #[test]
    fn surround_folds_every_channel_into_its_side_and_a_ragged_tail_is_dropped() {
        // Left, centre, right, left rear, right rear, bass.
        let lone = |channel: usize| {
            let mut samples = vec![0; 9];
            samples[channel] = 16384;
            let folded = frames(&pcm(6, samples, None));
            assert_eq!(folded.len(), 1);
            folded[0]
        };
        assert_eq!(lone(0), Frame::new(0.5, 0.0));
        assert_eq!(lone(2), Frame::new(0.0, 0.5), "the right channel is the third of the file");
        assert_eq!(lone(3), Frame::new(0.5, 0.0));
        assert_eq!(lone(4), Frame::new(0.0, 0.5));
        for both in [lone(1), lone(5)] {
            assert!((both.left - 0.5 * FRAC_1_SQRT_2).abs() < 1e-6 && both.left == both.right);
        }
        let four = frames(&pcm(4, vec![8192, 0, 8192, 16384], None));
        assert_eq!(four, [Frame::new(0.5, 0.5)]);
    }

    #[test]
    fn a_mono_stream_keeps_its_power_and_a_stereo_one_its_level() {
        let mono = stream(&pcm(1, vec![16384], None)).frames[0];
        assert!((mono.left.powi(2) + mono.right.powi(2) - 0.25).abs() < 1e-6);
        assert_eq!(stream(&pcm(2, vec![16384, 0], None)).frames[0], Frame::new(0.5, 0.0));
    }

    #[test]
    fn loop_points_become_a_loop_region_in_seconds() {
        let looped = sound(&pcm(1, vec![0; 100], Some((10, 90))));
        assert!(looped.settings.loop_region.is_some());
        assert!(sound(&pcm(1, vec![0; 100], None)).settings.loop_region.is_none());
        assert_eq!(looped.frames.len(), 100);
    }
}

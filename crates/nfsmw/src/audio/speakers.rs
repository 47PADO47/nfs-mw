//! The menu selects one named channel at a time. Never start a test on
//! launch, hotplug or option restore. A new endpoint clears pending tones.
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const LABELS: [&str; 12] = [
    "speaker-front-left",
    "speaker-front-right",
    "speaker-centre",
    "speaker-bass",
    "speaker-back-left",
    "speaker-back-right",
    "speaker-side-left",
    "speaker-side-right",
    "speaker-top-front-left",
    "speaker-top-front-right",
    "speaker-top-back-left",
    "speaker-top-back-right",
];
static REAR: AtomicBool = AtomicBool::new(false);
static CHANNELS: AtomicUsize = AtomicUsize::new(0);
static SELECTED: AtomicUsize = AtomicUsize::new(0);
static REQUEST: AtomicUsize = AtomicUsize::new(0);

#[cfg(windows)]
pub(super) fn wide() -> bool {
    CHANNELS.load(Ordering::Acquire) >= 6
}

pub fn name() -> &'static str {
    let count = CHANNELS.load(Ordering::Acquire);
    let at = SELECTED.load(Ordering::Relaxed);
    if count == 0 {
        return "options-unavailable";
    }
    if at == 0 || at > count {
        return "speaker-select";
    }
    if count == 6 && at >= 5 && !REAR.load(Ordering::Acquire) {
        return LABELS[at + 1];
    }
    LABELS[at - 1]
}

pub fn step(forward: bool) {
    let n = CHANNELS.load(Ordering::Acquire);
    if n == 0 {
        return;
    }
    let old = SELECTED.load(Ordering::Relaxed);
    let next = match forward {
        true => old % n + 1,
        false => (old.max(1) + n - 2) % n + 1,
    };
    SELECTED.store(next, Ordering::Relaxed);
    REQUEST.store(next, Ordering::Release);
}

#[cfg(any(windows, test))]
#[derive(Default)]
pub(super) struct TestTone {
    channel: usize,
    index: u32,
}

#[cfg(any(windows, test))]
impl TestTone {
    pub fn connect(channels: usize, rear: bool) -> Self {
        REQUEST.store(0, Ordering::Release);
        SELECTED.store(0, Ordering::Relaxed);
        REAR.store(rear, Ordering::Release);
        CHANNELS.store(channels, Ordering::Release);
        Self::default()
    }

    pub fn mix(&mut self, data: &mut [f32], channels: usize, rate: u32, master: f32) {
        let request = REQUEST.swap(0, Ordering::Acquire);
        if request != 0 {
            self.channel = request;
            self.index = 0;
        }
        if self.channel == 0 || self.channel > channels {
            return;
        }
        let hz = if self.channel == 4 { 60. } else { 480. };
        let length = rate / 2;
        for frame in data.chunks_exact_mut(channels) {
            if self.index >= length {
                self.channel = 0;
                break;
            }
            let ramp = (self.index.min(length - self.index) as f32 * 50. / rate as f32).min(1.);
            let phase = std::f32::consts::TAU * hz * self.index as f32 / rate as f32;
            let v = &mut frame[self.channel - 1];
            *v = (*v + master * 0.08 * ramp * phase.sin()).clamp(-1., 1.);
            self.index += 1;
        }
    }
}

/// A receiver can offer a multichannel mix format without declaring its
/// physical speakers. In Automatic keep half the centre power in the front
/// pair. Explicit Surround and the channel test stay discrete.
#[cfg(any(windows, test))]
pub(super) fn protect_centre(pcm: &mut [f32], channels: usize) {
    for frame in pcm.chunks_exact_mut(channels) {
        let centre = frame[2];
        frame[2] *= std::f32::consts::FRAC_1_SQRT_2;
        frame[0] = (frame[0] + centre * 0.5).clamp(-1., 1.);
        frame[1] = (frame[1] + centre * 0.5).clamp(-1., 1.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unconfirmed_centre_survives_front_only_playback_at_constant_total_power() {
        for channels in [6, 8] {
            let mut pcm = [0.; 8];
            pcm[2] = 0.5;
            protect_centre(&mut pcm, channels);
            assert_eq!(pcm[..2], [0.25, 0.25]);
            assert!((pcm.iter().map(|x| x * x).sum::<f32>() - 0.25).abs() < 1e-6);
        }
    }

    #[test]
    fn speaker_test_is_opt_in_and_only_drives_the_displayed_channel() {
        for channels in [2, 6, 8, 12] {
            let mut tone = TestTone::connect(channels, false);
            let mut frames = vec![0.; channels * 25000];
            tone.mix(&mut frames, channels, 48000, 1.);
            assert!(frames.iter().all(|v| *v == 0.));
            for (i, label) in LABELS.iter().take(channels).enumerate() {
                frames.fill(0.);
                step(true);
                assert_eq!(name(), if channels == 6 && i >= 4 { LABELS[i + 2] } else { *label });
                tone.mix(&mut frames, channels, 48000, 1.);
                assert!(frames.iter().any(|v| v.abs() > 0.05));
                assert!(
                    frames.iter().enumerate().all(|(j, v)| *v == 0. || (j % channels == i && j / channels < 24000))
                );
            }
        }
        TestTone::connect(6, true);
        step(false);
        assert_eq!(name(), "speaker-back-right");
        TestTone::connect(0, false);
    }
}

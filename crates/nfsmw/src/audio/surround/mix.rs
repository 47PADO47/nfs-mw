//! Windows PCM order is FL FR FC LFE BL BR. The movie surrounds go to the
//! side pair on 7.1. No centre fold, bass redirection or extra LFE gain.
use super::super::speaker_output::Format;
use std::collections::VecDeque;

pub(super) const HZ: f64 = 44100.0;
pub(super) type Frame = [i16; 6];

/// Integrated loudness of PC stereo minus Windows-decoded 5.1 in dB.
/// See docs/formats/video.md. Clips without a measured 5.1 mix keep stereo.
pub(super) fn level(stem: &str) -> Option<f32> {
    let db = match stem {
        "attract_movie" => 0.3,
        "blacklist_01" | "blacklist_02" | "blacklist_03" | "blacklist_05" | "blacklist_08" | "blacklist_14" => 3.9,
        "blacklist_04" | "blacklist_12" | "blacklist_15" => 4.0,
        "blacklist_06" => 3.8,
        "blacklist_07" => 3.6,
        "blacklist_09" | "blacklist_11" => 3.7,
        "blacklist_10" | "blacklist_13" => 4.1,
        "psa" => 1.4,
        "storyfmv_bla134" => 0.1,
        "storyfmv_bus12" => -0.4,
        "storyfmv_cro06_coh06a" => -0.3,
        "storyfmv_her136" | "storyfmv_pin11" | "storyfmv_rac01" => -0.2,
        "storyfmv_rap30" => -2.7,
        "storyfmv_raz08" => -0.8,
        "storyfmv_saf25" => -2.8,
        _ => return None,
    };
    Some(10.0_f32.powf(db / 20.0))
}

#[derive(Default)]
pub(super) struct Mix {
    pub frames: VecDeque<Frame>,
    pub first: usize,
    pub cursor: f64,
    pub volume: f32,
    target: f32,
    remaining: u32,
}

impl Mix {
    pub fn buffered(&self) -> usize {
        (self.first + self.frames.len()).saturating_sub(self.cursor as usize)
    }

    pub fn discard_old(&mut self) {
        // Keep 100 ms behind the playhead for resume after a pause.
        let keep = (self.cursor as usize).saturating_sub(4410);
        let discard = keep.saturating_sub(self.first).min(self.frames.len());
        self.frames.drain(..discard);
        self.first += discard;
    }

    /// Interpolate between source frames and ramp changes over 10 ms. During
    /// a pause only the fade advances. Return false on starvation or end of track.
    pub fn render(&mut self, out: &mut [f32], format: Format, target: f32, paused: bool) -> bool {
        let step = HZ / f64::from(format.rate);
        if self.target != target {
            self.target = target;
            self.remaining = format.rate / 100;
        }
        out.fill(0.);
        for dst in out.chunks_exact_mut(format.channels) {
            if paused && self.volume == 0. {
                break;
            }
            if self.remaining > 0 {
                self.volume += (target - self.volume) / self.remaining as f32;
                self.remaining -= 1;
            }
            let Some(index) = (self.cursor as usize).checked_sub(self.first) else { return false };
            let Some(b) = self.frames.get(index + 1) else { return false };
            let a = &self.frames[index];
            let t = self.cursor.fract() as f32;
            for k in 0..6 {
                let v = f32::from(a[k]) * (1.0 - t) + f32::from(b[k]) * t;
                let channel = if k < 4 { k } else { format.channels - 6 + k };
                dst[channel] = (v * self.volume / 32768.).clamp(-1., 1.);
            }
            self.cursor += step;
        }
        true
    }
}

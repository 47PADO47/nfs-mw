//! Import playback never opens a file or waits for a decoder on the game thread.
use std::sync::mpsc::sync_channel;

use super::catalog::{Media, Track};
use super::decode;
use crate::audio::radio::feeder::{self, FileSource};
use crate::audio::radio::stream::{Block, StreamData};

impl Track {
    pub(in crate::audio::radio) fn start(&self) -> Result<StreamData, String> {
        let (sender, blocks) = sync_channel(16);
        let sample_rate = self.rate;
        let media = self.media.clone();
        std::thread::Builder::new()
            .name("music-stream".into())
            .spawn(move || {
                let mut level = Level::default();
                let send = |mut block: Block| {
                    level.apply(&mut block);
                    sender.send(block).is_ok()
                };
                let result = match media {
                    Media::File(path) => decode::stream(&path, sample_rate, send),
                    Media::Carbon { path, mpf, chain } => FileSource::open(&path)
                        .map(|file| {
                            feeder::stream(&mpf, &file, &chain, send);
                        })
                        .map_err(|e| e.to_string()),
                };
                if let Err(error) = result {
                    log::warn!("music stream unavailable: {error}");
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(StreamData { sample_rate, blocks })
    }
}

/// The median of the first fifteen seconds of the installed radio tracks was 0.263 RMS.
/// Follow the mean stereo power, ignoring silence. Limit the running window to about
/// 15 seconds, cap boosts at 6 dB, and interpolate gain between consecutive blocks.
const TARGET: f32 = 0.26;
#[derive(Default)]
struct Level {
    power: f32,
    blocks: u32,
    gain: Option<f32>,
}

impl Level {
    fn apply(&mut self, frames: &mut Block) {
        let mut power = 0.0;
        for frame in &mut *frames {
            if !frame.left.is_finite() || !frame.right.is_finite() {
                *frame = kira::Frame::ZERO;
            }
            power += frame.left * frame.left + frame.right * frame.right;
        }
        let power = power / (2.0 * frames.len().max(1) as f32);
        if power > 0.001 {
            self.blocks = (self.blocks + 1).min(75);
            self.power += (power - self.power) / self.blocks as f32;
        }
        if self.blocks == 0 {
            return;
        }
        let target = (TARGET / self.power.sqrt()).min(2.0);
        let start = self.gain.unwrap_or(target);
        // Keep abrupt jumps after a quiet intro in check. Recover gradually to avoid pumping.
        let end = target.min(start + 0.01).min(0.44 / power.sqrt().max(0.001));
        let step = (end - start) / frames.len().max(1) as f32;
        for (i, frame) in frames.iter_mut().enumerate() {
            let gain = start + step * i as f32;
            frame.left = limit(frame.left * gain);
            frame.right = limit(frame.right * gain);
        }
        self.gain = Some(end);
    }
}

fn limit(sample: f32) -> f32 {
    if sample.abs() <= 0.9 {
        return sample;
    }
    sample.signum() * (0.9 + 0.1 * ((sample.abs() - 0.9) * 10.0).tanh())
}

#[test]
fn loud_blocks_are_attenuated_without_amplifying_silence_or_changing_balance() {
    let mut frames = vec![kira::Frame::new(1.0, -0.5); 512];
    let mut level = Level::default();
    level.apply(&mut frames);
    assert!((0.31..0.35).contains(&frames[0].left));
    assert_eq!(frames[0].right, -0.5 * frames[0].left);
    frames.fill(kira::Frame::ZERO);
    level.apply(&mut frames);
    assert!(frames.iter().all(|f| *f == kira::Frame::ZERO));
}

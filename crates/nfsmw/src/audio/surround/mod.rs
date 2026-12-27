//! A movie shares Kira's source clock and track fader with the rest of the
//! scene. A bounded worker decodes the optional discrete recording. Keep PC
//! audio current throughout, including on device changes or a decoder underrun.
mod mix;
#[cfg(test)]
mod tests;

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::thread;

use super::{Audio, OutputManager, multichannel, speaker_output::Format};
use crate::movie::Alternative;
use kira::{
    Frame,
    info::Info,
    sound::{
        Sound, SoundData,
        static_sound::{StaticSoundData, StaticSoundHandle},
    },
};
use mix::{HZ, Mix};

struct Movie {
    pc: StaticSoundData,
    alternate: Option<Playback>,
}

struct Soundtrack {
    pc: Box<dyn Sound>,
    alternate: Option<Playback>,
}

struct Playback {
    rx: mpsc::Receiver<Vec<mix::Frame>>,
    enabled: Arc<AtomicBool>,
    mix: Mix,
    gain: f32,
    blend: f32,
    playing: bool,
}

impl Playback {
    fn new(movie: Alternative, gain: f32, enabled: Arc<AtomicBool>) -> Option<Self> {
        let name = movie.stem();
        let gain = gain * mix::level(name)?;
        let (tx, rx) = mpsc::sync_channel(12);
        thread::Builder::new()
            .name("movie-wma".into())
            .spawn(move || {
                if let Err(e) = movie.audio(|block| tx.send(block).is_ok()) {
                    log::warn!("{name}: cannot decode movie surround ({e:#})");
                }
            })
            .ok()?;
        let mut mix = Mix::default();
        mix.frames.reserve(44100);
        Some(Self { rx, enabled, mix, gain, blend: 0., playing: false })
    }

    fn process(&mut self, pc: &mut [Frame], dt: f64) {
        let advance = pc.len() as f64 * dt * HZ;
        let next = self.mix.cursor + advance;
        self.mix.discard_old();
        // Keep the worker bounded, even if a decode started late. No waits
        // or filesystem access on this thread.
        for _ in 0..4 {
            if self.mix.buffered() >= 13230 {
                break;
            }
            let Ok(block) = self.rx.try_recv() else { break };
            if self.mix.frames.len() + block.len() > self.mix.frames.capacity() {
                self.playing = false;
                self.mix.cursor = next;
                return;
            }
            self.mix.frames.extend(block);
            self.mix.discard_old();
        }
        let enabled = self.enabled.load(Ordering::Acquire);
        let buffered = self.mix.buffered();
        self.playing = enabled && buffered >= if self.playing { 1103 } else { 8820 };
        let mut pcm = [0.; multichannel::BLOCK * 8];
        let rate = dt.recip().round() as u32;
        let mut used = false;
        multichannel::active(|bus| {
            let channels = bus.channels;
            let block = &mut pcm[..pc.len() * channels];
            if (!self.playing && self.blend == 0.) || buffered <= advance.ceil() as usize + 1 {
                return;
            }
            if !self.mix.render(block, Format { channels, rate }, 1., false) {
                return;
            }
            used = true;
            let step = 100. / rate as f32;
            for ((frame, row), bed) in pc.iter_mut().zip(block.chunks_exact(channels)).zip(&mut bus.group) {
                let target = if self.playing { 1. } else { 0. };
                self.blend += (target - self.blend).clamp(-step, step);
                *frame *= 1. - self.blend;
                for (dst, sample) in bed.iter_mut().zip(row) {
                    *dst += sample * self.gain * self.blend;
                }
            }
        });
        if !used {
            self.blend = 0.;
        }
        self.mix.cursor = next;
    }
}

impl SoundData for Movie {
    type Handle = StaticSoundHandle;
    type Error = <StaticSoundData as SoundData>::Error;
    fn into_sound(self) -> Result<(Box<dyn Sound>, Self::Handle), Self::Error> {
        let (pc, handle) = self.pc.into_sound()?;
        Ok((Box::new(Soundtrack { pc, alternate: self.alternate }), handle))
    }
}
impl Sound for Soundtrack {
    fn on_start_processing(&mut self) {
        self.pc.on_start_processing();
    }
    fn process(&mut self, out: &mut [Frame], dt: f64, info: &Info) {
        self.pc.process(out, dt, info);
        if !self.pc.finished()
            && let Some(alternate) = &mut self.alternate
        {
            alternate.process(out, dt);
        }
    }
    fn finished(&self) -> bool {
        self.pc.finished()
    }
}

impl Audio {
    pub(super) fn play_clip(
        &mut self,
        pc: StaticSoundData,
        movie: Option<Alternative>,
        gain: f32,
    ) -> Result<(), String> {
        let live = matches!(self.output.as_ref().map(|o| &o.manager), Some(OutputManager::Device(_)));
        let Some(movie) = movie.filter(|_| live && self.movie_surround && super::speakers::wide()) else {
            return self.play_music(pc);
        };
        let enabled = Arc::new(AtomicBool::new(true));
        let Some(alternate) = Playback::new(movie, gain, enabled.clone()) else {
            return self.play_music(pc);
        };
        self.stop_music("replaced");
        let seconds = pc.duration().as_secs_f64();
        let handle = self.output()?.movie.play(Movie { pc, alternate: Some(alternate) }).map_err(|e| e.to_string())?;
        self.surround = Some(enabled);
        self.track_movie(handle, seconds);
        Ok(())
    }

    pub(super) fn update_surround(&mut self) {
        if let Some(enabled) = &self.surround {
            enabled.store(self.movie_surround, Ordering::Release);
        }
    }
}

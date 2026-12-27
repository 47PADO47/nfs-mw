//! Movie-only shared speaker stream. The original stereo handle keeps running.
//! Hand over only once the speaker device and a bounded PCM prebuffer are ready.
mod mix;
#[cfg(test)]
mod tests;

use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Result, ensure};
use kira::{Decibels, Tween, sound::static_sound::StaticSoundHandle};

use super::{Audio, OutputManager, speaker_output::Stream, volume};
use crate::movie::Alternative;
use mix::{HZ, Mix};

#[derive(Clone, Copy, Default)]
struct Control {
    ready: bool,
    position: Option<(f64, Instant)>,
    master: f32,
    paused: bool,
    stop: bool,
}

pub(super) struct Playback {
    control: Arc<Mutex<Control>>,
    worker: thread::JoinHandle<()>,
    pc_gain: f32,
    switched: bool,
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.control.lock().unwrap_or_else(|e| e.into_inner()).stop = true;
    }
}

impl Audio {
    pub(super) fn start_surround(&mut self, movie: Option<Alternative>, gain: f32) {
        if !self.movie_surround || !matches!(self.output.as_ref().map(|o| &o.manager), Some(OutputManager::Device(_))) {
            return;
        }
        let Some(movie) = movie else { return };
        let name = movie.stem();
        let Some(level) = mix::level(name) else { return };
        let control = Arc::new(Mutex::new(Control::default()));
        let shared = control.clone();
        let worker = thread::Builder::new().name("movie-speakers".into()).spawn(move || {
            if let Err(e) = play(movie, level * gain, &shared) {
                log::warn!("{name}: using PC movie audio ({e:#})");
            }
        });
        match worker {
            Ok(worker) => self.surround = Some(Playback { control, worker, pc_gain: gain, switched: false }),
            Err(e) => log::warn!("{name}: using PC movie audio ({e})"),
        }
    }

    pub(super) fn update_surround(&mut self) {
        let Some(playback) = self.surround.as_mut() else { return };
        let Some((pc, _)) = self.music.as_mut() else {
            self.surround = None;
            return;
        };
        if !playback.update(pc, self.movie_surround, self.volumes.master, self.race_paused) {
            self.surround = None;
        }
    }
}

impl Playback {
    fn update(&mut self, pc: &mut StaticSoundHandle, enabled: bool, master: f32, paused: bool) -> bool {
        if !enabled || self.worker.is_finished() || pc.state() == kira::sound::PlaybackState::Stopped {
            if self.switched {
                pc.set_volume(volume::decibels(self.pc_gain), Tween::default());
            }
            return false;
        }
        let mut state = self.control.lock().unwrap_or_else(|e| e.into_inner());
        state.master = volume::decibels(master).as_amplitude();
        state.paused = paused;
        state.position = Some((pc.position(), Instant::now()));
        if state.ready && !paused && !self.switched {
            pc.set_volume(Decibels::SILENCE, Tween::default());
            self.switched = true;
        }
        true
    }
}

type Shared = Mutex<Control>;

fn play(movie: Alternative, gain: f32, control: &Shared) -> Result<()> {
    let Some(mut out) = Stream::open()? else { return Ok(()) };
    let format = out.format();
    let (tx, rx) = mpsc::sync_channel(12);
    let name = movie.stem();
    thread::Builder::new().name("movie-wma".into()).spawn(move || {
        if let Err(e) = movie.audio(|block| tx.send(block).is_ok()) {
            log::warn!("{name}: cannot decode movie surround ({e:#})");
        }
    })?;
    let mut mix = Mix::default();
    let mut buffer = Vec::new();
    let mut last_check = Instant::now();
    let mut last_write = Instant::now();
    let mut started = false;
    let mut was_paused = false;
    let mut stopping = false;
    loop {
        // Never hold the control lock while touching a device, decoding or sleeping.
        let state = *control.lock().unwrap_or_else(|e| e.into_inner());
        if state.stop && !started {
            return Ok(());
        }
        let Some((at, stamp)) = state.position else {
            thread::sleep(Duration::from_millis(3));
            continue;
        };
        let position = (at + if state.paused { 0. } else { stamp.elapsed().as_secs_f64() }) * HZ;
        if !started || (was_paused && !state.paused) {
            mix.cursor = position;
        }
        mix.discard_old();
        while mix.buffered() < 13230 {
            match rx.try_recv() {
                Ok(block) => mix.frames.extend(block),
                Err(mpsc::TryRecvError::Disconnected) if !started => return Ok(()),
                Err(_) => break,
            }
        }
        if !started {
            if mix.buffered() < 8820 || state.paused || at == 0. {
                thread::sleep(Duration::from_millis(3));
                continue;
            }
            ensure!(out.still_default()?, "speaker configuration changed");
            log::info!("{name}: movie surround on {format:?}");
        }
        let (queued, free) = out.space()?;
        ensure!(!started || last_write.elapsed() < Duration::from_millis(500), "speaker stream stalled");
        stopping |= state.stop || mix.buffered() < 4410;
        if last_check.elapsed() >= Duration::from_millis(250) {
            stopping |= !out.still_default()?;
            last_check = Instant::now();
        }
        let padding = f64::from(queued) * HZ / f64::from(format.rate);
        if started && !state.paused {
            if was_paused {
                // New samples will follow the silence already in the device buffer.
                mix.cursor = position + padding;
            } else {
                stopping |= (mix.cursor - padding - position).abs() > 0.1 * HZ;
            }
        }
        if free > 0 {
            buffer.resize(free as usize * format.channels, 0.);
            let muted = stopping || state.paused;
            let target = if muted { 0. } else { gain * state.master };
            ensure!(mix.render(&mut buffer, format, target, muted), "short movie soundtrack");
            out.submit(&buffer)?;
            last_write = Instant::now();
            if !started {
                out.start()?;
                control.lock().unwrap_or_else(|e| e.into_inner()).ready = true;
                started = true;
            }
            was_paused = state.paused;
            if stopping && mix.volume == 0. {
                // Let the final ramp reach the DAC before releasing the stream.
                let pending = out.space()?.0;
                thread::sleep(Duration::from_secs_f64(f64::from(pending) / f64::from(format.rate)));
                return Ok(());
            }
        }
        thread::sleep(Duration::from_millis(3));
    }
}

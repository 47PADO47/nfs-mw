//! One owner for render time, endpoint changes and retries. No COM calls,
//! blocking shutdown or device enumeration on the game thread.
use super::{multichannel::Mixer, speaker_output::Stream, speakers::TestTone};
use crate::settings::AudioOutput;
use anyhow::{Result, ensure};
use kira::backend::{Backend, Renderer};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Control {
    done: AtomicBool,
    mode: AtomicU8,
    master: AtomicU32,
}

impl Control {
    fn mode(&self) -> AudioOutput {
        AudioOutput::ALL[usize::from(self.mode.load(Ordering::Acquire))]
    }
    fn running(&self, mode: AudioOutput) -> bool {
        !self.done.load(Ordering::Acquire) && self.mode() == mode
    }
}

pub(super) struct Device(Arc<Control>);

impl Device {
    pub fn configure(&self, output: AudioOutput, master: f32) {
        self.0.mode.store(output as u8, Ordering::Release);
        self.0.master.store(master.to_bits(), Ordering::Relaxed);
    }
}

impl Backend for Device {
    type Settings = AudioOutput;
    type Error = std::io::Error;

    fn setup(mode: AudioOutput, _: usize) -> Result<(Self, u32), Self::Error> {
        Ok((Self(Arc::new(Control { mode: AtomicU8::new(mode as u8), ..Default::default() })), 48000))
    }

    fn start(&mut self, renderer: Renderer) -> Result<(), Self::Error> {
        let control = self.0.clone();
        thread::Builder::new().name("game-audio".into()).spawn(move || {
            let mut player = Player { renderer, mixer: Mixer::default(), rate: 48000 };
            let mut warned = false;
            while !control.done.load(Ordering::Acquire) {
                let mode = control.mode();
                let result = player.output(&control, mode);
                TestTone::connect(0, false);
                if let Err(e) = result {
                    if !warned {
                        log::warn!("audio output unavailable, retrying: {e:#}");
                    }
                    warned = true;
                    // Continue the graph while disconnected. Scene clocks, fades,
                    // speech completion and bounded decoder queues must keep moving.
                    for _ in 0..50 {
                        if !control.running(mode) {
                            break;
                        }
                        player.discard();
                        thread::sleep(Duration::from_millis(10));
                    }
                    continue;
                }
                warned = false;
            }
        })?;
        Ok(())
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        self.0.done.store(true, Ordering::Release);
    }
}

struct Player {
    renderer: Renderer,
    mixer: Mixer,
    rate: u32,
}

impl Player {
    fn change_rate(&mut self, rate: u32) {
        if self.rate != rate {
            self.renderer.on_change_sample_rate(rate);
            self.rate = rate;
        }
    }

    fn discard(&mut self) {
        let mut scratch = [0.; 3840];
        let count = (self.rate as usize / 100).min(scratch.len() / 2);
        self.mixer.render(&mut self.renderer, &mut scratch[..count * 2], 2);
    }

    fn output(&mut self, control: &Control, mode: AudioOutput) -> Result<()> {
        if matches!(mode, AudioOutput::Automatic | AudioOutput::Spatial) {
            match self.spatial(control, mode) {
                Ok(()) => return Ok(()),
                Err(e) => log::info!("spatial output unavailable, using speakers: {e:#}"),
            }
        }
        self.play(control, mode)
    }

    fn spatial(&mut self, control: &Control, mode: AudioOutput) -> Result<()> {
        let mut output = super::spatial_output::Spatial::open()?;
        self.change_rate(48000);
        let mut test = TestTone::connect(output.speakers(), false);
        let mut check = Instant::now();
        log::info!("audio Windows spatial sound, {} static channels", output.speakers());
        while control.running(mode) {
            if check.elapsed() >= Duration::from_millis(500) {
                if !output.still_default()? {
                    break;
                }
                check = Instant::now();
            }
            output.update(self.mixer.wanted(), |pcm, count, height| {
                let positions = self.mixer.spatial(&mut self.renderer, pcm, count, height);
                test.mix(
                    pcm,
                    super::multichannel::objects::WIDTH,
                    self.rate,
                    f32::from_bits(control.master.load(Ordering::Relaxed)),
                );
                positions
            })?;
        }
        Ok(())
    }

    fn play(&mut self, control: &Control, mode: AudioOutput) -> Result<()> {
        let mut stream = Stream::open()?;
        let format = stream.format();
        self.change_rate(format.rate);
        let channels = match mode {
            AudioOutput::Stereo => 2,
            _ if stream.surround => format.channels,
            _ => 2,
        };
        let mut test = TestTone::connect(channels, stream.rear_pair);
        let capacity = stream.space()?.1 as usize;
        ensure!(capacity > 0 && capacity <= self.rate as usize, "invalid speaker buffer");
        let mut data = vec![0.; capacity * format.channels];
        let mut started = false;
        let mut check = Instant::now();
        let mut progress = check;
        log::info!("audio {mode}, {channels} channels at {} Hz", self.rate);
        while control.running(mode) {
            if check.elapsed() >= Duration::from_millis(500) {
                if !stream.still_default()? {
                    break;
                }
                check = Instant::now();
            }
            let (_, free) = stream.space()?;
            if free == 0 {
                ensure!(progress.elapsed() < Duration::from_secs(1), "speaker clock stalled");
                thread::sleep(Duration::from_millis(2));
                continue;
            }
            let frames = free as usize;
            ensure!(frames <= capacity, "speaker buffer changed");
            let pcm = &mut data[..frames * channels];
            self.mixer.render(&mut self.renderer, pcm, channels);
            if mode == AudioOutput::Automatic && channels >= 6 && !stream.confirmed {
                super::speakers::protect_centre(pcm, channels);
            }
            test.mix(pcm, channels, self.rate, f32::from_bits(control.master.load(Ordering::Relaxed)));
            if channels != format.channels {
                // Kira's original output on wide devices: front pair, then silence.
                for i in (0..frames).rev() {
                    let at = i * format.channels;
                    data.copy_within(i * 2..i * 2 + 2, at);
                    data[at + 2..at + format.channels].fill(0.);
                }
            }
            stream.submit(&data[..frames * format.channels])?;
            if !started {
                stream.start()?;
                started = true;
            }
            progress = Instant::now();
        }
        Ok(())
    }
}

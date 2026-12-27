//! Native scene recordings use L C R Ls Rs LFE. Keep the existing downmix
//! for stereo (even its rounding) and resample the discrete pairs in lockstep.
//! One Kira sound owns every lane so track admission and removal are atomic.
use super::{BLOCK, active};
use crate::audio::pcm;
use ea_audio::Pcm;
use kira::{
    Decibels, Frame, Tween,
    info::Info,
    sound::{
        PlaybackState, Sound, SoundData,
        static_sound::{StaticSoundData, StaticSoundHandle},
    },
};

pub(in crate::audio) struct Clip(Vec<StaticSoundData>);
pub(in crate::audio) struct Handle(Vec<StaticSoundHandle>);
struct Scene(Vec<Box<dyn Sound>>);

impl Clip {
    pub fn new(pcm: &Pcm) -> Self {
        let mut lanes = vec![pcm::stream(pcm)];
        if pcm.channels == 6 {
            for [l, r] in [[0, 2], [1, 5], [3, 4]] {
                let frames = pcm
                    .samples
                    .as_chunks::<6>()
                    .0
                    .iter()
                    .map(|s| Frame::new(f32::from(s[l]), f32::from(s[r])) * (1. / 32768.))
                    .collect();
                lanes.push(StaticSoundData {
                    sample_rate: pcm.sample_rate,
                    frames,
                    settings: Default::default(),
                    slice: None,
                });
            }
        }
        Self(lanes)
    }

    pub fn at(mut self, late: f64, level: Decibels) -> Self {
        for lane in &mut self.0 {
            *lane = lane.start_position(late).volume(level);
        }
        self
    }
}

impl Handle {
    #[cfg(test)]
    pub fn single(voice: StaticSoundHandle) -> Self {
        Self(vec![voice])
    }
    pub fn state(&self) -> PlaybackState {
        self.0[0].state()
    }
    pub fn pause(&mut self, tween: Tween) {
        for voice in &mut self.0 {
            voice.pause(tween);
        }
    }
    pub fn resume(&mut self, tween: Tween) {
        for voice in &mut self.0 {
            voice.resume(tween);
        }
    }
    pub fn stop(&mut self, tween: Tween) {
        for voice in &mut self.0 {
            voice.stop(tween);
        }
    }
    pub fn set_volume(&mut self, level: Decibels, tween: Tween) {
        for voice in &mut self.0 {
            voice.set_volume(level, tween);
        }
    }
}

impl SoundData for Clip {
    type Handle = Handle;
    type Error = <StaticSoundData as SoundData>::Error;
    fn into_sound(self) -> Result<(Box<dyn Sound>, Handle), Self::Error> {
        let mut sources = Vec::new();
        let mut handles = Vec::new();
        for lane in self.0 {
            let (sound, handle) = lane.into_sound()?;
            sources.push(sound);
            handles.push(handle);
        }
        Ok((Box::new(Scene(sources)), Handle(handles)))
    }
}

impl Sound for Scene {
    fn on_start_processing(&mut self) {
        for lane in &mut self.0 {
            lane.on_start_processing();
        }
    }

    fn process(&mut self, out: &mut [Frame], dt: f64, info: &Info) {
        let (fold, lanes) = self.0.split_at_mut(1);
        fold[0].process(out, dt, info);
        if lanes.is_empty() {
            return;
        }
        let mut scratch = [Frame::ZERO; BLOCK];
        for (index, lane) in lanes.iter_mut().enumerate() {
            let frames = &mut scratch[..out.len()];
            lane.process(frames, dt, info);
            active(|bus| {
                let channel = [0, 2, bus.channels - 2][index];
                for (bed, pair) in bus.group.iter_mut().zip(frames) {
                    bed[channel] += pair.left;
                    bed[channel + 1] += pair.right;
                }
                out.fill(Frame::ZERO);
            });
        }
    }

    fn finished(&self) -> bool {
        self.0[0].finished()
    }
}

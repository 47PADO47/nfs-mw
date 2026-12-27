//! Retain the full bearing alongside the exact static-sound stereo control.
use super::{Panner, Placement};
use crate::audio::{Audio, Group, shaped};
use kira::{
    Frame, Tween,
    info::Info,
    sound::{
        PlaybackState, Sound, SoundData,
        static_sound::{StaticSoundData, StaticSoundHandle},
    },
};
use std::sync::{
    Arc,
    atomic::{AtomicU16, Ordering},
};

pub(in crate::audio) struct Handle {
    pub voice: StaticSoundHandle,
    angle: Arc<AtomicU16>,
}

impl Handle {
    pub fn state(&self) -> PlaybackState {
        self.voice.state()
    }
    pub fn stop(&mut self, tween: Tween) {
        self.voice.stop(tween);
    }
    pub fn move_to(&mut self, azimuth: u16, tween: Tween) {
        self.angle.store(azimuth, Ordering::Relaxed);
        self.voice.set_panning(shaped::pan(azimuth), tween);
    }
}

struct Data(StaticSoundData, u16, Option<Placement>);
struct Moment {
    source: Box<dyn Sound>,
    angle: Arc<AtomicU16>,
    place: Option<Placement>,
    pan: Panner,
}

impl SoundData for Data {
    type Error = <StaticSoundData as SoundData>::Error;
    type Handle = Handle;
    fn into_sound(self) -> Result<(Box<dyn Sound>, Handle), Self::Error> {
        let (source, voice) = self.0.into_sound()?;
        let angle = Arc::new(AtomicU16::new(self.1));
        Ok((
            Box::new(Moment { source, angle: angle.clone(), place: self.2, pan: Panner::default() }),
            Handle { voice, angle },
        ))
    }
}

impl Sound for Moment {
    fn on_start_processing(&mut self) {
        self.source.on_start_processing();
    }
    fn process(&mut self, out: &mut [Frame], dt: f64, info: &Info) {
        self.source.process(out, dt, info);
        if let Some(place) = self.place {
            self.pan.route(out, 0, place, self.angle.load(Ordering::Relaxed), false);
        }
    }
    fn finished(&self) -> bool {
        self.source.finished()
    }
}

impl Audio {
    pub(in crate::audio) fn play_moment(
        &mut self,
        group: Group,
        data: StaticSoundData,
        angle: u16,
        place: Option<Placement>,
    ) -> Result<Handle, String> {
        let out = self.output()?;
        let track = match group {
            Group::Sfx => &mut out.sfx,
            _ => &mut out.world,
        };
        track.play(Data(data, angle, place)).map_err(|e| e.to_string())
    }
}

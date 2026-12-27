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
use kira::{
    Panning, Parameter,
    command::{CommandReader, CommandWriter, command_writer_and_reader},
};

pub(in crate::audio) struct Handle {
    pub voice: StaticSoundHandle,
    angle: CommandWriter<(u16, Tween)>,
}

impl Handle {
    pub fn state(&self) -> PlaybackState {
        self.voice.state()
    }
    pub fn stop(&mut self, tween: Tween) {
        self.voice.stop(tween);
    }
    pub fn move_to(&mut self, azimuth: u16, tween: Tween) {
        self.angle.write((azimuth, tween));
    }
}

struct Data(StaticSoundData, u16, Option<Placement>);
struct Moment {
    source: Box<dyn Sound>,
    angle: u16,
    position: CommandReader<(u16, Tween)>,
    stereo: Parameter<Panning>,
    place: Option<Placement>,
    pan: Panner,
}

impl SoundData for Data {
    type Error = <StaticSoundData as SoundData>::Error;
    type Handle = Handle;
    fn into_sound(self) -> Result<(Box<dyn Sound>, Handle), Self::Error> {
        let stereo = Parameter::new(self.0.settings.panning, Panning::CENTER);
        let (source, voice) = self.0.panning(Panning::CENTER).into_sound()?;
        let (angle, position) = command_writer_and_reader();
        Ok((
            Box::new(Moment { source, angle: self.1, position, stereo, place: self.2, pan: Panner::default() }),
            Handle { voice, angle },
        ))
    }
}

impl Sound for Moment {
    fn on_start_processing(&mut self) {
        self.source.on_start_processing();
        if let Some((angle, tween)) = self.position.read() {
            self.angle = angle;
            self.stereo.set(shaped::pan(angle).into(), tween);
        }
    }
    fn process(&mut self, out: &mut [Frame], dt: f64, info: &Info) {
        self.source.process(out, dt, info);
        let n = out.len() as f64;
        self.stereo.update(dt * n, info);
        if super::enabled()
            && let Some(place) = self.place
        {
            self.pan.route(out, 0, place, self.angle, false);
            return;
        }
        // Keep Kira's exact stereo interpolation, after source volume and fade.
        for (i, frame) in out.iter_mut().enumerate() {
            *frame = frame.panned(self.stereo.interpolated_value((i + 1) as f64 / n));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::replay::ReplayBackend;
    use kira::{AudioManager, AudioManagerSettings};

    #[test]
    fn moment_stereo_matches_native_panning_during_motion() {
        let new = || {
            AudioManager::<ReplayBackend>::new(AudioManagerSettings { backend_settings: 48000, ..Default::default() })
                .unwrap()
        };
        let data = StaticSoundData {
            sample_rate: 44100,
            frames: vec![Frame::new(-0.15, 0.2); 8000].into(),
            slice: None,
            settings: Default::default(),
        }
        .panning(shaped::pan(12345));
        let (mut original, mut routed) = (new(), new());
        let mut a = original.play(data.clone()).unwrap();
        let mut b = routed.play(Data(data, 12345, Some(Placement::Point))).unwrap();
        for angle in [12345, 32768, 16384, 50000, 0] {
            let tween = Tween { duration: std::time::Duration::ZERO, ..Default::default() };
            a.set_panning(shaped::pan(angle), tween);
            b.move_to(angle, tween);
            let x = original.backend_mut().render(473);
            let y = routed.backend_mut().render(473);
            assert!(x.iter().zip(y).all(|(a, b)| a.to_bits() == b.to_bits()));
        }
    }
}

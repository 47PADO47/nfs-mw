//! The mixer's output: the sound device, the silent output of hidden runs ([`super::silent`]) or the test replay.
#[cfg(windows)]
use super::device::Device as DefaultBackend;
#[cfg(not(windows))]
use kira::DefaultBackend;
use kira::backend::Backend;
use kira::track::{MainTrackBuilder, TrackBuilder, TrackHandle};
use kira::{AudioManager, AudioManagerSettings, Tween};

use super::multichannel::{self, Tap};
use super::silent::SilentBackend;
use super::{Output, filter, wet};

pub(super) enum OutputManager {
    Device(Box<AudioManager<DefaultBackend>>),
    Silent(Box<AudioManager<SilentBackend>>),
    #[cfg(test)]
    Replay(Box<AudioManager<super::replay::ReplayBackend>>),
}

impl OutputManager {
    pub(super) fn add_sub_track(&mut self, builder: TrackBuilder) -> Result<TrackHandle, String> {
        match self {
            Self::Device(manager) => manager.add_sub_track(builder).map_err(|e| e.to_string()),
            Self::Silent(manager) => manager.add_sub_track(builder).map_err(|e| e.to_string()),
            #[cfg(test)]
            Self::Replay(manager) => manager.add_sub_track(builder).map_err(|e| e.to_string()),
        }
    }
    pub(super) fn volume(&mut self, volume: kira::Decibels, tween: Tween) {
        match self {
            Self::Device(manager) => manager.main_track().set_volume(volume, tween),
            Self::Silent(manager) => manager.main_track().set_volume(volume, tween),
            #[cfg(test)]
            Self::Replay(manager) => manager.main_track().set_volume(volume, tween),
        }
    }
    /// The trace's name for this output.
    pub(super) fn kind(&self) -> &'static str {
        match self {
            Self::Device(_) => "device",
            Self::Silent(_) => "silent",
            #[cfg(test)]
            Self::Replay(_) => "replay",
        }
    }
}

/// The tracks every output has, in the order the mixer graph expects them.
pub(super) fn tracks<B: Backend>(
    settings: B::Settings,
    wrap: impl FnOnce(AudioManager<B>) -> OutputManager,
) -> Result<Output, String>
where
    B::Error: std::fmt::Debug,
    B::Settings: Default,
{
    let mut main = MainTrackBuilder::new();
    let wet = main.add_effect(wet::Bus::builder());
    main.add_effect(Tap::Master);
    let manager = AudioManager::<B>::new(AudioManagerSettings {
        main_track_builder: main,
        backend_settings: settings,
        ..Default::default()
    })
    .map_err(|e| format!("{e:?}"))?;
    let mut manager = wrap(manager);
    let mut parents = Vec::new();
    let mut sfx = multichannel::group(&mut manager, &mut parents, Tap::Group)?;
    let ambience = sfx.add_sub_track(TrackBuilder::new()).map_err(|e| e.to_string())?;
    let mut world = multichannel::group(&mut manager, &mut parents, Tap::Group)?;
    let MusicTracks { music, songs, pursuit_music, music_filter } = music_tracks(&mut manager)?;
    let mut engine = multichannel::group(&mut manager, &mut parents, Tap::Group)?;
    let hud = manager.add_sub_track(TrackBuilder::new())?;
    let radio = multichannel::group(&mut manager, &mut parents, Tap::Centre)?;
    let movie = multichannel::group(&mut manager, &mut parents, Tap::Group)?;
    Ok(Output {
        plain: PlainTracks::new(&mut sfx, &mut world, &mut engine)?,
        manager,
        parents,
        sfx,
        world,
        music,
        songs,
        pursuit_music,
        movie,
        music_filter,
        engine,
        hud,
        radio,
        wet,
        ambience,
    })
}

/// Mod and preview samples without an authored mixer output still need
/// live controls. Nest them under the same pause and presentation gates.
pub(super) struct PlainTracks {
    pub sfx: TrackHandle,
    pub world: TrackHandle,
    pub engine: TrackHandle,
}

impl PlainTracks {
    pub fn new(sfx: &mut TrackHandle, world: &mut TrackHandle, engine: &mut TrackHandle) -> Result<Self, String> {
        let child = |track: &mut TrackHandle| track.add_sub_track(TrackBuilder::new()).map_err(|e| e.to_string());
        Ok(Self { sfx: child(sfx)?, world: child(world)?, engine: child(engine)? })
    }
}

/// The music group and the two tracks inside it.
pub(super) struct MusicTracks {
    pub music: TrackHandle,
    pub songs: TrackHandle,
    pub pursuit_music: TrackHandle,
    pub music_filter: filter::CutoffHandle,
}

pub(super) fn music_tracks(manager: &mut OutputManager) -> Result<MusicTracks, String> {
    let mut builder = TrackBuilder::new();
    let music_filter = builder.add_effect(filter::MusicFilterBuilder);
    let mut music = manager.add_sub_track(builder)?;
    let songs = music.add_sub_track(TrackBuilder::new()).map_err(|e| e.to_string())?;
    let pursuit_music = music.add_sub_track(TrackBuilder::new()).map_err(|e| e.to_string())?;
    Ok(MusicTracks { music, songs, pursuit_music, music_filter })
}

impl Output {
    /// The default sound device, or with `silent` the silent output that opens no device.
    pub(super) fn open(silent: bool, mode: crate::settings::AudioOutput) -> Result<Self, String> {
        if silent {
            log::info!("audio: silent output (no sound device is opened)");
            return tracks::<SilentBackend>((), |manager| OutputManager::Silent(Box::new(manager)));
        }
        #[cfg(not(windows))]
        let mode = {
            let _ = mode;
            Default::default()
        };
        tracks::<DefaultBackend>(mode, |manager| OutputManager::Device(Box::new(manager)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_silent_choice_builds_the_silent_manager() {
        let output = Output::open(true, Default::default()).unwrap();
        assert_eq!(output.manager.kind(), "silent");
    }
}

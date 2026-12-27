//! Sound output: `kira` plays what the decoders (`ea-audio`) and the synthesiser (`blackbox-ginsu`) produce.
//!
//! [`Audio`] owns the output device, four mixer groups (effects, music, engine, HUD) under a master volume and a
//! cache of the sounds read from the install's banks. Without a usable device it still exists and every
//! call fails with a message, so the game runs silent instead of stopping.

mod aems;
#[cfg(test)]
mod capture;
mod car;
mod chase;
pub mod common_effects;
pub use chase::events::{Crash, EventLog, WorldEvent};
#[cfg(test)]
pub use chase::feed::Vehicle;
pub use chase::feed::{CopFeed, Formation, HeliFeed, PlayerFeed, RoadblockFeed, SpeechFeed, StatusFeed};
pub use chase::radio::tables as radio_tables;
pub use chase::radio::trace as radio_trace;
pub use chase::roam::{RoamEvent, RoamFeed};
pub use common_effects::CommonEvent;
pub use heli::HeliFrame;
pub use siren::{SirenFrame, SirenSource};
pub mod environment;
pub mod environment_context;
mod filter;
mod output;
#[cfg(test)]
mod replay;
mod shaped;
mod spatial;
mod speedbreaker;
mod view;
mod wet;
pub use view::{AudioView, Thunderclap};
pub mod cell_call;
pub mod commands;
mod coverage;
mod decode_worker;
pub mod eatrax_preview;
mod engine;
mod explosion;
mod fx;
mod heli;
mod interactive;
pub mod menu;
mod menu_ambience;
mod mixer;
mod moment_recordings;
mod moment_stream;
mod multichannel;
pub mod nis;
pub mod oneshot;
mod pause;
mod pcm;
mod plugin;
mod preload;
pub mod preview;
pub mod preview_play;
mod radio;
mod radio_static;
mod record;
mod refs;
mod scene_sound;
mod silent;
mod siren;
#[cfg(windows)]
mod speaker_output;
mod speech;
mod stream_levels;
mod streams;
#[cfg(windows)]
mod surround;
mod thunder;
mod trace;
pub mod traffic;
mod tuning;
mod volume;
mod world_effects;
pub use world_effects::WorldEffectAudio;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use blackbox_attrib::Database;
use ea_audio::abk::Bank;
use game_install::GameDir;
use kira::Tween;
use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle};
use kira::track::TrackHandle;
use nfsmw_data::sound::{CarSound, EngineLoops, SoundUpgrades};
use output::OutputManager;

pub use car::{
    CarAudioTelemetry, CarContact, CarEvent, CarSoundState, CarSoundTick, ContactSource, ContactVehicle, RoadContext,
    RoadTerrain,
};
pub use engine::{EngineHandle, EngineMix, EngineVoice, LoopMix};
pub use interactive::{MusicInput, PursuitFeed};
pub use menu_ambience::MenuRoom;
pub use plugin::AudioPlugin;
pub use radio::NowPlaying;
pub use silent::request_silent_output;
pub use volume::{Group, Volumes};

struct Output {
    manager: OutputManager,
    parents: Vec<TrackHandle>,
    sfx: TrackHandle,
    world: TrackHandle,
    music: TrackHandle,
    /// The songs and the pursuit music, inside `music`, each at its authored level (`stream_levels.rs`).
    songs: TrackHandle,
    ambience: TrackHandle,
    pursuit_music: TrackHandle,
    /// The sound of a movie: beside the volume groups, so only the master volume moves it.
    movie: TrackHandle,
    music_filter: filter::CutoffHandle,
    engine: TrackHandle,
    /// The HUD's cues (`Group::Hud`).
    hud: TrackHandle,
    /// The static around the police radio's lines (`Group::Radio`), at the speech volume.
    radio: TrackHandle,
    wet: wet::Bus,
}

pub struct Audio {
    output: Option<Output>,
    trace: trace::Trace,
    traffic: traffic::TrafficAudio,
    heli: heli::Slot,
    sirens: siren::Slot,
    common: common_effects::CommonPlayback,
    menu: menu::MenuPlayer,
    wet: wet::Slot,
    speedbreaker: speedbreaker::Slot,
    explosion: explosion::Slot,
    thunder: thunder::Slot,
    /// The one moment stream the moment recordings share.
    moments: moment_stream::Stream,
    /// The decoded recordings of the moments, and whether a drive's were asked for (`preload_moments`).
    recordings: moment_recordings::Recordings,
    moments_preloaded: bool,
    nis: nis::NisAudio,
    stream_levels: stream_levels::Slot,
    radio_static: radio_static::Slot,
    dir: GameDir,
    volumes: Volumes,
    world_muted: bool,
    photo: Option<bool>,
    race_paused: bool,
    movie_active: bool,
    /// The bytes of the banks read so far, by path under `SOUND/`.
    banks: HashMap<String, Arc<Vec<u8>>>,
    module_banks: HashMap<String, Arc<blackbox_aems::ModuleBank>>,
    /// Decoded bank sounds by (bank path, index), filled by the frame thread and by the decode worker.
    decoder: decode_worker::Decoder,
    sound_channels: HashMap<(String, usize), u16>,
    impact_counter: u32,
    prop_sounds: HashMap<u32, Arc<nfsmw_data::sound::CollisionSounds>>,
    vehicle_sounds: HashMap<u32, Arc<nfsmw_data::sound::CollisionSounds>>,
    world_effects: world_effects::Slot,
    /// The engine the `engine` console command plays, with the car it belongs to.
    pub test_engine: Option<(EngineHandle, CarSound)>,
    /// The engine of the car being driven.
    car: Option<car::CarAudio>,
    /// The collision stitches of `InGameB.bun`, once read.
    stitches: Option<Arc<Vec<nfsmw_data::sound::Stitch>>>,
    /// The radio, loaded when first needed.
    radio: radio::RadioSlot,
    menu_bed: menu_ambience::Bed,
    /// Whether the settings let the radio play (the `radio` console command can still start it).
    radio_wanted: bool,
    /// The police dispatch's speech, loaded when first needed.
    speech: speech::SpeechSlot,
    /// The weather edge of a chase, the one cue the speech machine does not own.
    chase_cues: chase::Cues,
    /// The speech machine of the chase: what the cops and dispatch say, when, and with which parameters.
    chase_radio: chase::ChaseRadio,
    /// The chase tuning read from the database, with the roadblock and 911 fields of each heat level seen.
    chase_data: chase::ChaseData,
    /// Which air-support line groups the chase may say (the RevisedAirSupport switches).
    air_support: chase::AirSupport,
    /// The pursuit music, which takes the songs' place while a chase is on.
    interactive: interactive::Interactive,
    /// Bank sounds that could not be loaded, so each is reported once.
    missing: HashSet<(String, usize)>,
    /// The car and upgrade selectors whose sound failed, avoiding repeated loads every frame.
    failed: Option<(String, SoundUpgrades)>,
    /// The engine of player 2's car in a co-op session: a second voice of the same kind (`drive_second_car`).
    second_car: Option<car::CarAudio>,
    /// The selectors of player 2's car whose sound failed, as `failed` keeps them for the first car.
    second_failed: Option<(String, SoundUpgrades)>,
    /// The scene's soundtrack that is playing (a movie's sound), with its trace instance, kept so it can be stopped
    /// when the movie or the scene goes.
    music: Option<(StaticSoundHandle, u64)>,
    #[cfg(windows)]
    movie_surround: bool,
    #[cfg(windows)]
    surround: Option<surround::Playback>,
    /// The host's scene-change count the scene's sounds were last stopped for (`scene_sound.rs`).
    scene_seen: u32,
}

/// A car's engine voice and the data that maps its RPM to the loops' frequency.
pub struct CarEngine {
    pub voice: EngineVoice,
    pub sound: CarSound,
}

impl CarEngine {
    /// The lowest frequency of the accelerate loop, in the loop's units.
    pub fn accel_min_frequency(&self) -> f32 {
        self.voice.accel.tables().min_frequency()
    }
}

impl Audio {
    fn contact_sound(
        &mut self,
        prop: u32,
        vehicle: Option<ContactVehicle>,
    ) -> Option<Arc<nfsmw_data::sound::CollisionSounds>> {
        let Some(vehicle) = vehicle else {
            return (prop != 0).then(|| self.prop_sound(prop)).flatten();
        };
        if let Some(sound) = self.vehicle_sounds.get(&vehicle.profile) {
            return Some(sound.clone());
        }
        let database = self.database().ok()?;
        let sound = Arc::new(nfsmw_data::sound::CollisionSounds::vehicle(&database, vehicle.profile));
        self.vehicle_sounds.insert(vehicle.profile, sound.clone());
        Some(sound)
    }
    fn prop_sound(&mut self, profile: u32) -> Option<Arc<nfsmw_data::sound::CollisionSounds>> {
        if let Some(sound) = self.prop_sounds.get(&profile) {
            return Some(sound.clone());
        }
        let database = self.database().ok()?;
        let sound = Arc::new(nfsmw_data::sound::CollisionSounds::prop(&database, profile));
        self.prop_sounds.insert(profile, sound.clone());
        Some(sound)
    }
    /// Open the default output device. When there is none, or it fails, the returned value is silent and says
    /// why in the log.
    pub fn new(dir: GameDir, volumes: Volumes) -> Self {
        let output = match Output::open(silent::wanted()) {
            Ok(output) => Some(output),
            Err(e) => {
                log::warn!("no sound: {e}");
                None
            }
        };
        Self::with_output(dir, volumes, output)
    }

    fn with_output(dir: GameDir, volumes: Volumes, output: Option<Output>) -> Self {
        let mut audio = Self {
            output,
            trace: trace::Trace::default(),
            traffic: traffic::TrafficAudio::default(),
            heli: heli::Slot::default(),
            sirens: siren::Slot::default(),
            common: common_effects::CommonPlayback::default(),
            menu: menu::MenuPlayer::default(),
            wet: wet::Slot::default(),
            speedbreaker: speedbreaker::Slot::default(),
            explosion: explosion::Slot::default(),
            thunder: thunder::Slot::default(),
            moments: moment_stream::Stream::default(),
            recordings: moment_recordings::Recordings::default(),
            moments_preloaded: false,
            nis: nis::NisAudio::default(),
            stream_levels: stream_levels::Slot::default(),
            radio_static: radio_static::Slot::default(),
            dir,
            volumes,
            world_muted: false,
            photo: None,
            race_paused: false,
            movie_active: false,
            banks: HashMap::new(),
            module_banks: HashMap::new(),
            decoder: decode_worker::Decoder::default(),
            sound_channels: HashMap::new(),
            impact_counter: 0,
            prop_sounds: HashMap::new(),
            vehicle_sounds: HashMap::new(),
            world_effects: world_effects::Slot::default(),
            test_engine: None,
            car: None,
            stitches: None,
            radio: radio::RadioSlot::default(),
            menu_bed: Default::default(),
            radio_wanted: true,
            speech: speech::SpeechSlot::default(),
            chase_cues: chase::Cues::new(),
            chase_radio: chase::ChaseRadio::new(
                speech::random::Rng::for_run(crate::parity::seed::Stream::ChaseRadio).next_seed(),
            ),
            chase_data: chase::ChaseData::default(),
            air_support: chase::AirSupport::default(),
            interactive: interactive::Interactive::default(),
            missing: HashSet::new(),
            failed: None,
            second_car: None,
            second_failed: None,
            music: None,
            #[cfg(windows)]
            movie_surround: true,
            #[cfg(windows)]
            surround: None,
            scene_seen: 0,
        };
        if let Some(path) = std::env::var_os("NFSMW_AUDIO_TRACE")
            && let Err(error) = audio.start_trace(std::path::Path::new(&path))
        {
            log::warn!("{error}");
        }
        let kind = audio.output.as_ref().map_or("none", |output| output.manager.kind());
        audio.trace.note("output", kind);
        audio.set_volumes(volumes);
        audio
    }

    /// Whether sound comes out.
    pub fn available(&self) -> bool {
        self.output.is_some()
    }

    pub fn volumes(&self) -> Volumes {
        self.volumes
    }

    pub fn set_volumes(&mut self, volumes: Volumes) {
        self.volumes = volumes;
        let Some(out) = self.output.as_mut() else { return };
        out.wet.volumes(volumes);
        let tween = Tween::default();
        out.manager.volume(volume::decibels(volumes.master), tween);
        out.sfx.set_volume(volume::decibels(volumes.sfx), tween);
        out.music.set_volume(volume::decibels(volumes.music), tween);
        out.hud.set_volume(volume::decibels(volumes.hud), tween);
        self.set_world_levels();
    }

    fn set_world_levels(&mut self) {
        let Some(out) = self.output.as_mut() else { return };
        let gain = if self.world_muted { 0.0 } else { self.stream_levels.world_gain() };
        let engine = self.volumes.engine * gain;
        let world = self.volumes.sfx * gain;
        out.world.set_volume(volume::decibels(world), Tween::default());
        out.engine.set_volume(volume::decibels(engine), Tween::default());
        out.wet.world_levels(engine, world);
    }

    fn output(&mut self) -> Result<&mut Output, String> {
        self.output.as_mut().ok_or_else(|| "no sound device".to_owned())
    }

    /// The bytes of a bank (`IG_GLOBAL/Stich_Collision_MB.abk`, relative to `SOUND/`), read once.
    fn bank_bytes(&mut self, bank: &str) -> Result<Arc<Vec<u8>>, String> {
        if let Some(bytes) = self.banks.get(bank) {
            return Ok(bytes.clone());
        }
        let bytes = match self.decoder.take_file(bank) {
            Some(bytes) => bytes,
            None => {
                let _trace = blackbox_trace::scope("Audio: read a bank");
                Arc::new(self.dir.read(&format!("SOUND/{bank}")).map_err(|e| format!("{bank}: {e:#}"))?)
            }
        };
        self.banks.insert(bank.to_owned(), bytes.clone());
        Ok(bytes)
    }

    /// How many sounds a bank holds.
    pub fn bank_len(&mut self, bank: &str) -> Result<usize, String> {
        let bytes = self.bank_bytes(bank)?;
        let parsed = Bank::parse(&bytes).map_err(|e| format!("{bank}: {e}"))?;
        Ok(parsed.sounds().len())
    }

    /// Sound number `index` of `bank`, decoded (and kept for next time). A sound the decode worker has decoded ahead
    /// (see `preload`) is taken from the table, one it is decoding is waited for, and any other is decoded here.
    pub fn bank_sound(&mut self, bank: &str, index: usize) -> Result<StaticSoundData, String> {
        let decoded = match self.decoder.acquire(bank, index) {
            decode_worker::Found::Ready(decoded) => decoded,
            decode_worker::Found::Failed(error) => return Err(error),
            decode_worker::Found::Mine(claim) => {
                let _trace = blackbox_trace::scope("Audio: decode a sound now");
                let bytes = self.bank_bytes(bank);
                claim.decode(bank, bytes)?
            }
        };
        self.sound_channels.entry((bank.to_owned(), index)).or_insert(decoded.channels);
        Ok(decoded.data)
    }

    /// Play a sound in a group.
    pub fn play(&mut self, group: Group, data: StaticSoundData) -> Result<StaticSoundHandle, String> {
        let out = self.output()?;
        let track = match group {
            Group::Sfx => &mut out.sfx,
            Group::World => &mut out.world,
            Group::Music => &mut out.music,
            Group::Engine => &mut out.engine,
            Group::Hud => &mut out.hud,
            Group::Radio => &mut out.radio,
        };
        track.play(data).map_err(|e| e.to_string())
    }

    /// Plays a scene's soundtrack (a movie's sound), in place of the one playing. No volume group moves it: a movie has
    /// its own level (`docs/specs/stream-levels.md`, section 6).
    pub fn play_music(&mut self, data: StaticSoundData) -> Result<(), String> {
        self.stop_music("replaced");
        let seconds = data.duration().as_secs_f64();
        let handle = self.output()?.movie.play(data).map_err(|e| e.to_string())?;
        let instance = self.trace.instance();
        self.trace_stream(streams::Event::Start, streams::Kind::Movie, instance, &format!("seconds={seconds:.3}"));
        self.music = Some((handle, instance));
        Ok(())
    }

    /// Stops the soundtrack, if one is playing; `reason` goes to the audio trace.
    pub fn stop_music(&mut self, reason: &str) {
        #[cfg(windows)]
        {
            self.surround = None;
        }
        let Some((mut handle, instance)) = self.music.take() else { return };
        let event = match handle.state() {
            kira::sound::PlaybackState::Stopped => streams::Event::End,
            _ => streams::Event::Stop,
        };
        handle.stop(Tween::default());
        self.trace_stream(event, streams::Kind::Movie, instance, reason);
    }

    /// The gameplay database, shared by the session (see `nfsmw_data::shared::attributes`).
    fn database(&mut self) -> Result<Arc<Database>, String> {
        nfsmw_data::shared::attributes(&self.dir).map_err(|e| format!("ATTRIBUTES.BIN: {e:#}"))
    }

    /// The engine sound of car type `car` (`BMWM3GTR`) at stock levels: its Ginsu loops, decoded.
    pub fn load_car_engine(&mut self, car: &str) -> Result<CarEngine, String> {
        self.load_car_engine_upgraded(car, SoundUpgrades::default())
    }

    /// The sound set of car `car`: its records in the database at the installed performance levels, or, for a car a
    /// mod added (which has none), the class-wide defaults and the shared banks (`generic_car_sound`).
    pub(super) fn sound_set(&mut self, car: &str, upgrades: SoundUpgrades) -> Result<CarSound, String> {
        let _trace = blackbox_trace::scope("Audio: look up a sound set");
        let db = self.database()?;
        if nfsmw_data::car::mods::has_own_sound(car) {
            return nfsmw_data::sound::generic_car_sound(&db, car).map_err(|e| format!("{car}: {e:#}"));
        }
        // A mod car may sound like an installed car.
        let like = nfsmw_data::car::mods::sound(car).unwrap_or(car);
        nfsmw_data::sound::car_sound(&db, like, upgrades).map_err(|e| format!("{car}: {e:#}"))
    }

    /// The engine and effects sound set selected by the installed performance levels.
    pub fn load_car_engine_upgraded(&mut self, car: &str, upgrades: SoundUpgrades) -> Result<CarEngine, String> {
        let set = self.sound_set(car, upgrades)?;
        self.preload_sound_set(&set);
        let loops = EngineLoops::load(&self.dir, &set.engine).map_err(|e| format!("{car}: {e:#}"))?;
        let accel = loops.accel.ok_or_else(|| format!("{car} has no Ginsu engine loop"))?;
        let voice = EngineVoice { accel, decel: loops.decel, start: EngineMix::default() };
        Ok(CarEngine { voice, sound: set })
    }

    /// Start an engine voice; drop the handle to stop it.
    pub fn start_engine(&mut self, voice: EngineVoice) -> Result<EngineHandle, String> {
        let output = self.output()?;
        let handle = output.engine.play(voice).map_err(|e| e.to_string())?;
        handle.set_wet_sender(output.wet.sender(Group::Engine));
        Ok(handle)
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.car = None;
        self.second_car = None;
        self.traffic = Default::default();
        self.heli = Default::default();
        self.common = Default::default();
        self.test_engine = None;
        self.trace.stop();
    }
}

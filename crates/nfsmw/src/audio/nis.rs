//! The audio stream of a NIS scene (`SOUND/STREAMS/NISAudio.big`). Spec: `docs/specs/nis-events.md` section 7.
//!
//! The NIS player asks for audio through [`NisAudioRequest`], which its scene returns from `Scene::nis_audio`: the
//! scene's name while the scene plays, and `None` when it has none. The audio plugin starts the scene's take when the
//! request changes to a scene (the take decodes on a named thread and plays once it is ready), and stops the voice when
//! the request changes again. The NIS player can [`prefetch`] a scene's take while it loads the scene. Each frame the
//! plugin reports whether the voice still plays through `Scene::note_nis_audio`. A take that ends is not started again
//! until the request changes.
use super::radio::feeder::FileSource;
use super::streams::{Event, Kind};
use super::{Audio, multichannel::scene, volume};
use ea_audio::speech::{Sentences, SpeechIndex};
use game_install::GameDir;
use kira::Tween;
use kira::sound::PlaybackState;
#[cfg(test)]
use kira::sound::static_sound::StaticSoundHandle;
use nfsmw_data::sound::nis_take;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const INDEX: &str = "SOUND/STREAMS/NISAudio.idx";
const EVENTS: &str = "SOUND/STREAMS/NISAudio.evt";
const STREAM: &str = "SOUND/STREAMS/NISAudio.big";

/// What the NIS player wants playing. `scene` is the NIS scene's name while the scene plays, and `None` otherwise. A
/// scene outside the NIS table (an FMV, a replay or a moment) has no stream and plays nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NisAudioRequest {
    pub scene: Option<String>,
    pub countdown: bool,
    /// Distinguishes repeated one-shots of the same scene/section, such as a race restart.
    pub serial: u32,
}

/// The scene the voice was last asked for. A change stops the voice; a `Some` change also starts that scene.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Requested(Option<NisAudioRequest>);

impl Requested {
    /// Record `wanted`. Returns true when it differs from the last request, which means the voice must follow it.
    pub fn set(&mut self, wanted: Option<&NisAudioRequest>) -> bool {
        if self.0.as_ref() == wanted {
            return false;
        }
        self.0 = wanted.cloned();
        true
    }
}

/// The result of reading a take: `Ok(None)` when the scene has no stream.
type Take = Result<Option<scene::Clip>, String>;

/// A take being decoded on its own thread; the thread leaves the result in it.
type Slot = Arc<Mutex<Option<Take>>>;

/// The take [`prefetch`] started last, with the scene it is for. A take nobody claims stays until the next prefetch.
static PREFETCHED: Mutex<Option<Prefetched>> = Mutex::new(None);

struct Prefetched {
    scene: String,
    full: Option<Slot>,
    countdown: Option<Slot>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts decoding the take of `scene` on a named thread, so it is ready when the scene's audio is asked for. The NIS
/// player calls it when it starts loading the scene, so the decode overlaps with the scene's own load. Asking for the
/// scene's audio later uses this take; any other scene decodes its own.
pub fn prefetch(dir: &GameDir, scene: &str) {
    *lock(&PREFETCHED) = Some(Prefetched {
        scene: scene.to_owned(),
        full: Some(spawn_take(dir, scene, false)),
        countdown: Some(spawn_take(dir, scene, true)),
    });
}

/// The prefetched take of `scene`, if the last prefetch was for it by the same name.
fn claim_prefetched(scene: &str, countdown: bool) -> Option<Slot> {
    let mut prefetched = lock(&PREFETCHED);
    let entry = prefetched.as_mut()?;
    if entry.scene != scene {
        return None;
    }
    match countdown {
        true => entry.countdown.take(),
        false => entry.full.take(),
    }
}

fn spawn_take(dir: &GameDir, scene: &str, countdown: bool) -> Slot {
    let slot: Slot = Arc::default();
    let (dir, name, out) = (dir.clone(), scene.to_owned(), slot.clone());
    let spawned = std::thread::Builder::new().name("nis-audio".into()).spawn(move || {
        let take = load(&dir, &name, countdown);
        *lock(&out) = Some(take);
    });
    if let Err(error) = spawned {
        *lock(&slot) = Some(Err(format!("no decoding thread: {error}")));
    }
    slot
}

/// The voice of the NIS audio and the request it follows.
#[derive(Default)]
pub(super) struct NisAudio {
    requested: Requested,
    voice: Option<scene::Handle>,
    /// The trace instance and the scene of `voice`.
    voice_instance: u64,
    voice_scene: Option<String>,
    /// The scene whose take is being decoded, and the take when the thread is done.
    pending: Option<(String, Slot)>,
    /// When the take was asked for: the scene's clock runs from then on.
    asked: Option<Instant>,
    held_since: Option<Instant>,
}

impl Drop for NisAudio {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

thread_local! {
    /// A NIS scene was skipped since the audio plugin last looked ([`note_skip`]).
    static SKIPPED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static DDAY_SPEECH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The opening chase schedules this line separately from its cinematic stream.
pub fn note_dday_speech() {
    DDAY_SPEECH.set(true);
}

/// The player skipped the NIS scene: a skip clears the speech queue (`nis-player-2.md` section 13). Call it on the
/// main thread, where the audio plugin takes it before the frame's phone-call voices.
pub fn note_skip() {
    SKIPPED.with(|skipped| skipped.set(true));
}

fn take_skip() -> bool {
    SKIPPED.with(|skipped| skipped.replace(false))
}

/// Whether a skip waits for the audio plugin.
#[cfg(test)]
pub(super) fn skip_pending() -> bool {
    SKIPPED.with(std::cell::Cell::get)
}

impl NisAudio {
    pub(super) fn set_paused(&mut self, paused: bool) {
        self.hold_decode_clock(paused, Instant::now());
        if let Some(voice) = self.voice.as_mut() {
            match paused {
                true => voice.pause(Tween { duration: Duration::ZERO, ..Tween::default() }),
                false => voice.resume(Tween::default()),
            }
        }
    }

    fn hold_decode_clock(&mut self, paused: bool, now: Instant) {
        if paused {
            self.held_since.get_or_insert(now);
            return;
        }
        if let (Some(start), Some(asked)) = (self.held_since.take(), &mut self.asked) {
            // A request made inside a hold has no running time yet.
            *asked += now.duration_since(start.max(*asked));
        }
    }

    /// Whether the voice still plays. False when no scene is playing, when its take has ended, or while it is decoding.
    pub fn playing(&self) -> bool {
        self.voice.as_ref().is_some_and(|voice| voice.state() != PlaybackState::Stopped)
    }

    /// Puts `voice` in the place of a decoded take, for tests over an install without the NIS stream.
    #[cfg(test)]
    pub(super) fn set_voice(&mut self, voice: StaticSoundHandle) {
        self.voice = Some(scene::Handle::single(voice));
    }

    /// The scene whose take the voice plays.
    pub fn scene(&self) -> Option<&str> {
        self.voice.as_ref().and(self.voice_scene.as_deref())
    }

    /// Stop the voice at once, and forget a take that is still decoding. Returns the voice's trace instance and
    /// whether it still played, when there was a voice.
    pub fn stop(&mut self) -> Option<(u64, bool)> {
        self.pending = None;
        self.asked = None;
        let mut voice = self.voice.take()?;
        let playing = voice.state() != PlaybackState::Stopped;
        voice.stop(Tween { duration: Duration::ZERO, ..Tween::default() });
        Some((self.voice_instance, playing))
    }

    /// Forgets the voice once its take has run out. Returns its trace instance then.
    fn take_ended(&mut self) -> Option<u64> {
        let ended = self.voice.as_ref()?.state() == PlaybackState::Stopped;
        if !ended {
            return None;
        }
        self.voice = None;
        Some(self.voice_instance)
    }

    /// Starts reading the take of `scene` from the install: the prefetched one when there is one, else a new thread's.
    fn begin(&mut self, dir: &GameDir, scene: &str, countdown: bool) {
        let slot = claim_prefetched(scene, countdown).unwrap_or_else(|| spawn_take(dir, scene, countdown));
        self.pending = Some((scene.to_owned(), slot));
        self.asked = Some(Instant::now());
    }

    /// The take being decoded, once it is done.
    fn take_ready(&mut self) -> Option<(String, Take)> {
        let (_, slot) = self.pending.as_ref()?;
        let take = lock(slot).take()?;
        let (scene, _) = self.pending.take()?;
        Some((scene, take))
    }
}

/// The parsed speech index and events of the NIS stream. They are the same for the whole session.
struct Tables {
    index: SpeechIndex,
    sentences: Sentences,
}

/// The tables of the stream, parsed once per session (again when a mod replaces or edits a file).
fn tables(dir: &GameDir) -> Result<Arc<Tables>, String> {
    nfsmw_data::memo(dir, &[INDEX, EVENTS], || {
        let index = SpeechIndex::parse(&dir.read(INDEX)?)?;
        let sentences = Sentences::parse(&dir.read(EVENTS)?)?;
        Ok(Tables { index, sentences })
    })
    .map_err(|e| format!("{e:#}"))
}

/// The take `scene` plays, chosen as the audio plugin chooses it, without decoding it: `Ok(None)` when the scene has no
/// stream (for the scene report, `scenes/world/nis/report.rs`).
pub fn take_of(dir: &GameDir, scene: &str) -> Result<Option<nfsmw_data::sound::NisTake>, String> {
    let tables = tables(dir)?;
    Ok(nis_take(&tables.index, &tables.sentences, scene))
}

/// Read the take of `scene` from the install. `Ok(None)` when the scene has no stream.
fn load(dir: &GameDir, scene: &str, countdown: bool) -> Take {
    let tables = tables(dir)?;
    let take = match countdown {
        true => nfsmw_data::sound::nis_countdown_take(&tables.index, &tables.sentences, scene),
        false => nis_take(&tables.index, &tables.sentences, scene),
    };
    let Some(take) = take else { return Ok(None) };
    let path = dir.resolve(STREAM).ok_or("NISAudio.big missing")?;
    let file = FileSource::open(path).map_err(|e| e.to_string())?;
    let decoded = tables.index.banks()[take.bank].decode(&file, take.take).map_err(|e| e.to_string())?;
    Ok(Some(scene::Clip::new(&decoded)))
}

impl Audio {
    /// Follow the NIS player's request. A changed request stops the voice, and a scene starts decoding its take, which
    /// plays on the first update after it is ready, from as far in as the decoding took.
    pub(super) fn update_nis(&mut self, wanted: Option<&NisAudioRequest>) {
        if let Some(instance) = self.nis.take_ended() {
            self.trace_stream(Event::End, Kind::Nis, instance, "take over");
        }
        if !self.nis.requested.set(wanted) {
            if !self.streams_paused() {
                self.play_ready_nis_take();
            }
            return;
        }
        self.trace.record(super::trace::Record {
            event: "nis_request",
            detail: wanted.and_then(|request| request.scene.as_deref()).unwrap_or("stop"),
            params: &[
                i32::from(wanted.is_some_and(|request| request.countdown)),
                wanted.map_or(0, |request| request.serial as i32),
            ],
            ..Default::default()
        });
        self.stop_nis_voice("request changed");
        let Some(request) = wanted else { return };
        let Some(scene) = request.scene.as_deref() else { return };
        self.nis.begin(&self.dir, scene, request.countdown);
    }

    /// Plays the take that has finished decoding, if one has. A scene with no take, or a take that fails to load,
    /// plays nothing and says why in the log.
    fn play_ready_nis_take(&mut self) {
        let Some((scene, take)) = self.nis.take_ready() else { return };
        let sound = match take {
            Ok(Some(sound)) => sound,
            Ok(None) => {
                log::info!("NIS audio: {scene} has no stream");
                return;
            }
            Err(error) => {
                log::warn!("NIS audio unavailable for {scene}: {error}");
                return;
            }
        };
        // A take that was ready late starts where it would have been, in step with the picture.
        let late = self.nis.asked.map_or(0.0, |asked| asked.elapsed().as_secs_f64());
        let level = volume::decibels(self.stream_levels.nis(&scene));
        match self.output().and_then(|o| o.sfx.play(sound.at(late, level)).map_err(|e| e.to_string())) {
            Ok(voice) => {
                let instance = self.trace.instance();
                self.trace_stream(Event::Start, Kind::Nis, instance, &scene);
                self.nis.voice = Some(voice);
                self.nis.voice_instance = instance;
                self.nis.voice_scene = Some(scene);
            }
            Err(error) => log::warn!("NIS audio cannot play {scene}: {error}"),
        }
    }

    /// Keeps the voice at the authored level of its scene.
    pub(super) fn level_nis_voice(&mut self) {
        let Some(scene) = self.nis.scene() else { return };
        let level = volume::decibels(self.stream_levels.nis(scene));
        let Some(voice) = &mut self.nis.voice else { return };
        voice.set_volume(level, Tween::default());
    }

    /// Stop the NIS audio at once and forget its request, so the same scene starts again when asked for.
    pub(super) fn stop_nis(&mut self, reason: &str) {
        self.nis.requested.set(None);
        self.stop_nis_voice(reason);
    }

    /// Stops the NIS voice, if there is one, and says why in the audio trace.
    fn stop_nis_voice(&mut self, reason: &str) {
        let Some((instance, playing)) = self.nis.stop() else { return };
        let event = if playing { Event::Stop } else { Event::End };
        self.trace_stream(event, Kind::Nis, instance, reason);
    }

    /// A skipped NIS scene clears the speech queue and stops the line that sounds (`nis-player-2.md` sections 12 and
    /// 13): its phone call or speech line does not outlive the scene. Runs before the frame's new voices are served.
    pub(super) fn follow_nis_speech(&mut self) {
        let dday = DDAY_SPEECH.replace(false);
        if take_skip() {
            self.silence_speech("nis skipped");
        } else if dday && self.speech.audible() {
            match self.speech() {
                Ok(speech) => {
                    if let Some(event) = speech.dispatcher().find("D_Day") {
                        speech.request(event.id, 0);
                    } else {
                        log::warn!("opening chase: no D_Day speech event");
                    }
                }
                Err(error) => log::warn!("opening chase speech unavailable: {error}"),
            }
        }
    }

    /// Whether the NIS audio still plays.
    pub(super) fn nis_playing(&self) -> bool {
        self.nis.playing()
    }
}

#[cfg(test)]
#[path = "nis_delivery_tests.rs"]
mod delivery_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs installed NIS audio index, sentence table and stream"]
    fn installed_custom_race_countdown_has_its_own_audible_take() {
        let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let tables = tables(&dir).unwrap();
        let file = FileSource::open(dir.resolve(STREAM).unwrap()).unwrap();
        for scene in ["IntroNis02", "IntroNis04"] {
            let full = nis_take(&tables.index, &tables.sentences, scene).unwrap();
            let count = nfsmw_data::sound::nis_countdown_take(&tables.index, &tables.sentences, scene).unwrap();
            assert!(full.exact && count.exact);
            assert_ne!((full.bank, full.take), (count.bank, count.take));
            if scene == "IntroNis04" {
                assert_eq!((full.bank, full.take), (2, 14));
                assert_eq!((count.bank, count.take), (2, 15));
            }
            for (section, take) in [("complete", full), ("countdown", count)] {
                let pcm = tables.index.banks()[take.bank].decode(&file, take.take).unwrap();
                eprintln!(
                    "NIS_AUDIO scene={scene} section={section} bank={} take={} seconds={:.3} channels={}",
                    take.bank,
                    take.take,
                    pcm.duration_secs(),
                    pcm.channels
                );
                assert!(pcm.samples.iter().any(|sample| sample.abs_diff(0) > 100));
                assert!(pcm.duration_secs() > 0.0);
            }
        }
    }

    #[test]
    #[ignore = "needs installed NIS audio index, sentence table and stream"]
    fn installed_blacklist_and_end_scenes_select_their_own_audio() {
        use nfsmw_data::sound::{NIS_SCENES, nis_countdown_take};
        let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let tables = tables(&dir).unwrap();
        let file = FileSource::open(dir.resolve(STREAM).unwrap()).unwrap();
        let mut unique = std::collections::BTreeSet::new();
        for (row, &scene) in NIS_SCENES.iter().enumerate().skip(18) {
            let full = nis_take(&tables.index, &tables.sentences, scene);
            let countdown = nis_countdown_take(&tables.index, &tables.sentences, scene);
            if scene == "IntroNisBL01" {
                assert!(full.is_none() && countdown.is_none());
                continue;
            }
            let full = full.unwrap_or_else(|| panic!("missing {scene}"));
            let expected = match row {
                19..=23 => (0, (row - 19) * 2),
                24 => (0, 8),
                25..=26 => (0, 12),
                27..=35 => (0, (row - 19) * 2),
                36..=63 => (1, (row - 36) % 14),
                _ => (1, 14 + row - 64),
            };
            assert_eq!((full.bank, full.take), expected, "{scene}");
            assert_eq!(countdown.map(|t| (t.bank, t.take)), (row < 36).then_some((0, full.take + 1)), "{scene}");
            for take in [Some(full), countdown].into_iter().flatten() {
                if !unique.insert((take.bank, take.take)) {
                    continue;
                }
                let pcm = tables.index.banks()[take.bank].decode(&file, take.take).unwrap();
                assert!(pcm.samples.iter().any(|sample| sample.abs_diff(0) > 100), "silent {scene}");
            }
        }
        assert_eq!(unique.len(), 48);
    }

    #[test]
    fn a_request_changes_when_its_scene_section_or_serial_changes() {
        let mut requested = Requested::default();
        let intro = NisAudioRequest { scene: Some("IntroNis05".into()), countdown: false, serial: 0 };
        let countdown = NisAudioRequest { countdown: true, ..intro.clone() };
        assert!(!requested.set(None));
        assert!(requested.set(Some(&intro)));
        assert_eq!(requested, Requested(Some(intro.clone())));
        assert!(!requested.set(Some(&intro)));
        assert!(requested.set(Some(&countdown)), "skipping starts the countdown section of the same scene");
        let restart = NisAudioRequest { serial: 1, ..countdown };
        assert!(requested.set(Some(&restart)), "the same countdown must play again after Restart");
        assert!(!requested.set(Some(&restart)), "one request still starts only once");
        assert!(requested.set(None));
        assert_eq!(requested, Requested(None));
        assert!(!requested.set(None));
    }

    #[test]
    fn a_take_is_ready_once_its_thread_has_left_it() {
        let mut nis = NisAudio::default();
        assert!(nis.take_ready().is_none());
        let slot: Slot = Arc::default();
        nis.pending = Some(("IntroNis05".into(), slot.clone()));
        assert!(nis.take_ready().is_none(), "the thread is not done");
        *lock(&slot) = Some(Ok(None));
        let (scene, take) = nis.take_ready().expect("ready");
        assert_eq!(scene, "IntroNis05");
        assert!(matches!(take, Ok(None)));
        assert!(nis.take_ready().is_none(), "a take is taken once");
    }

    #[test]
    fn stopping_forgets_a_take_that_is_still_decoding() {
        let mut nis = NisAudio::default();
        nis.pending = Some(("IntroNis05".into(), Arc::default()));
        nis.stop();
        assert!(nis.pending.is_none());
    }

    #[test]
    fn a_new_voice_is_not_playing() {
        let nis = NisAudio::default();
        assert!(!nis.playing());
    }

    #[test]
    fn the_default_request_asks_for_nothing() {
        assert_eq!(NisAudioRequest::default().scene, None);
    }
}

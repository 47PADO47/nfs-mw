//! The decoded recordings of the moment stream (`SOUND/STREAMS/NISAudio.big`), shared by every voice that plays one.
//! Decoding a moment takes tens of milliseconds, so a drive's likely moments are decoded on a worker thread as it
//! starts (`Audio::preload_moments`); a voice that needs one earlier waits for the worker, or decodes it itself.
//! Specs: `scenery-effect-audio.md`, `speedbreaker-moment-audio.md`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use blackbox_attrib::{Database, vlt_hash};
use ea_audio::speech::SpeechIndex;
use game_install::GameDir;
use kira::sound::static_sound::StaticSoundData;
use nfsmw_data::sound::{MomentSound, all_impacts, moment_takes};

use super::radio::feeder::FileSource;
use super::{Audio, pcm};

const INDEX: &str = "SOUND/STREAMS/NISAudio.idx";
pub(super) const STREAM: &str = "SOUND/STREAMS/NISAudio.big";

/// The moments every drive can play, in the order they are prepared: the Speedbreaker's two, the three camera
/// shots, the petrol station and the thunder of a storm.
const DRIVE_MOMENTS: [&str; 8] = [
    "purs_break_start_fx",
    "purs_break_start_music",
    "spot_cop_camera",
    "jump_cam",
    "crash_cam",
    "expl_gas_station",
    "thunder_distant",
    "thunder_close",
];

/// One recording of a moment and where it is in the stream.
#[derive(Clone)]
pub(super) struct Take {
    pub bank: usize,
    pub take: usize,
    pub sound: StaticSoundData,
}

/// A moment's selectors and every recording they allow.
pub(super) struct Moment {
    pub definition: MomentSound,
    /// Never empty.
    pub takes: Vec<Take>,
}

impl Moment {
    /// The recording of a moment that has just one; the original's choice between more is not known.
    pub fn only(&self) -> Result<Take, String> {
        match self.takes.as_slice() {
            [take] => Ok(take.clone()),
            takes => Err(format!("moment selectors have {} matching takes; selection policy unavailable", takes.len())),
        }
    }
}

/// A moment's recordings, or why it has none.
type Loaded = Result<Arc<Moment>, String>;

/// The decoded moments of the session. Clones share them.
#[derive(Clone, Default)]
pub(super) struct Recordings {
    moments: Arc<Mutex<HashMap<u32, Arc<OnceLock<Loaded>>>>>,
}

impl Recordings {
    fn slot(&self, key: u32) -> Arc<OnceLock<Loaded>> {
        self.moments.lock().unwrap_or_else(PoisonError::into_inner).entry(key).or_default().clone()
    }

    /// The recordings of moment `key`: decoded once, by whoever asks first. Anyone else waits for that decode.
    pub fn get(&self, dir: &GameDir, key: u32) -> Loaded {
        let slot = self.slot(key);
        slot.get_or_init(|| {
            let _trace = blackbox_trace::scope("Audio: decode a moment");
            decode(dir, key).map(Arc::new)
        })
        .clone()
    }

    /// Decodes the moments `keys` names on a worker thread. Without a thread the first use of each decodes it, and
    /// the thunder, which only plays what is ready, stays silent.
    pub fn preload(&self, dir: &GameDir, keys: impl FnOnce(&Database) -> Vec<u32> + Send + 'static) {
        let (recordings, dir) = (self.clone(), dir.clone());
        let worker = move || {
            let Ok(db) = nfsmw_data::shared::attributes(&dir) else { return };
            for key in keys(&db) {
                if let Err(error) = recordings.get(&dir, key) {
                    log::debug!("moment {key:08X} unavailable: {error}");
                }
            }
        };
        if let Err(error) = std::thread::Builder::new().name("moment-audio".to_owned()).spawn(worker) {
            log::warn!("the moment recordings are not decoded ahead: {error}");
        }
    }

    /// Whether [`Self::get`] returns `key` without decoding or waiting.
    pub fn ready(&self, key: u32) -> bool {
        self.slot(key).get().is_some()
    }
}

/// The moments to prepare for a drive: the fixed ones, then those of the hits that can take the stream (see
/// `Audio::play_impact_sweetener`).
fn drive_moments(db: &Database) -> Vec<u32> {
    let mut keys: Vec<u32> = DRIVE_MOMENTS.map(vlt_hash).to_vec();
    let hits = all_impacts(db).into_iter().filter(|sound| sound.has("TWO_CAR") || sound.has("EVENT"));
    for key in hits.flat_map(|sound| sound.sweeteners).map(|sweetener| sweetener.moment) {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

fn decode(dir: &GameDir, key: u32) -> Result<Moment, String> {
    let db = nfsmw_data::shared::attributes(dir).map_err(|e| format!("ATTRIBUTES.BIN: {e:#}"))?;
    let definition = MomentSound::by_key(&db, key).ok_or_else(|| format!("moment {key:08X} missing"))?;
    let index = dir.read(INDEX).map_err(|e| e.to_string())?;
    let found = moment_takes(&index, definition)?;
    if found.is_empty() {
        return Err(format!("moment {key:08X} selects no recording"));
    }
    let parsed = SpeechIndex::parse(&index).map_err(|e| e.to_string())?;
    let path = dir.resolve(STREAM).ok_or("NISAudio.big missing")?;
    let file = FileSource::open(path).map_err(|e| e.to_string())?;
    let takes = found
        .into_iter()
        .map(|(bank, take)| {
            let decoded = parsed.banks()[bank].decode(&file, take).map_err(|e| e.to_string())?;
            Ok(Take { bank, take, sound: pcm::stream(&decoded) })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Moment { definition, takes })
}

impl Audio {
    /// Starts decoding the moments a drive is likely to play, once.
    pub(super) fn preload_moments(&mut self) {
        if self.moments_preloaded || self.output.is_none() {
            return;
        }
        self.moments_preloaded = true;
        self.recordings.preload(&self.dir, drive_moments);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires the installed original moment streams"]
    fn installed_drive_moments_decode_ahead_and_are_shared() {
        let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
        let recordings = Recordings::default();
        let keys = drive_moments(&nfsmw_data::shared::attributes(&dir).unwrap());
        assert!(keys.contains(&vlt_hash("car2car")), "a car crash is prepared");
        recordings.preload(&dir, drive_moments);
        let mut bytes = 0;
        for &key in &keys {
            let moment = recordings.get(&dir, key).unwrap();
            assert!(recordings.ready(key));
            assert!(Arc::ptr_eq(&moment, &recordings.get(&dir, key).unwrap()), "decoded once");
            bytes += moment.takes.iter().map(|take| size_of_val(&*take.sound.frames)).sum::<usize>();
        }
        assert!(bytes < 96 << 20, "{} moments take {} MB", keys.len(), bytes >> 20);
        println!("{} moments take {} MB", keys.len(), bytes >> 20);
    }
}

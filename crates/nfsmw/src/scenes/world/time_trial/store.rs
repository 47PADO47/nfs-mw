//! One versioned file per completed run slot. The small, independently checked
//! header is also the record. A truncated recording can still give times and splits.
//! The selector only reads headers. The original records file is never migrated.
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Result, ensure};
use nfsmw_net::record::crc32;
use serde::{Deserialize, Serialize};

use super::sample::{BYTES, LIMIT, Sample};

const MAGIC: &[u8; 8] = b"TIMETR01";
const HEADER_LIMIT: usize = 128 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Key {
    pub track: String,
    pub laps: u32,
    pub car: String,
}

impl Key {
    fn directory(&self, root: &Path) -> PathBuf {
        root.join(format!("{:08x}-{}", crc32(self.track.as_bytes()), self.laps))
    }
    fn path(&self, root: &Path, slot: Slot) -> PathBuf {
        let dir = self.directory(root);
        match slot {
            Slot::Best => dir.join(format!("{:08x}.best", crc32(self.car.as_bytes()))),
            Slot::Last => dir.join("track.last"),
        }
    }

    fn accepts(&self, other: &Self, slot: Slot) -> bool {
        self.track == other.track && self.laps == other.laps && (matches!(slot, Slot::Last) || self.car == other.car)
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Slot {
    Best,
    Last,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Look {
    pub preset: Option<String>,
    pub setup: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Record {
    pub key: Key,
    pub seconds: f32,
    pub splits: Vec<f32>,
    pub look: Look,
    pub checksum: u32,
}

pub(super) fn root() -> Option<PathBuf> {
    Some(crate::settings::Settings::config_path()?.parent()?.join("time-trial-v1"))
}

fn read_header(file: &mut impl Read) -> Result<Record> {
    let mut magic = [0; 8];
    file.read_exact(&mut magic)?;
    ensure!(&magic == MAGIC, "unknown time trial version");
    let mut word = || -> std::io::Result<u32> {
        let mut bytes = [0; 4];
        file.read_exact(&mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    };
    let length = word()? as usize;
    let checksum = word()?;
    ensure!(length <= HEADER_LIMIT, "oversized header");
    let mut data = vec![0; length];
    file.read_exact(&mut data)?;
    ensure!(crc32(&data) == checksum, "damaged header");
    let record: Record = serde_json::from_slice(&data)?;
    ensure!(
        record.seconds > 0.0
            && record.seconds <= 7200.0
            && (1..=8).contains(&record.key.laps)
            && record.splits.len() <= 15
            && record.splits.iter().all(|t| (0.0..=record.seconds).contains(t))
            && record.splits.windows(2).all(|s| s[0] <= s[1]),
        "invalid trial times"
    );
    Ok(record)
}

pub(super) fn load(root: &Path, key: &Key, slot: Slot, play: bool) -> Option<(Record, Vec<Sample>)> {
    let path = key.path(root, slot);
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(e) if matches!(slot, Slot::Last) && e.kind() == std::io::ErrorKind::NotFound => {
            // Earlier builds wrote a last run per model. Keep the newest until the next finish.
            let latest = fs::read_dir(key.directory(root))
                .ok()?
                .flatten()
                .filter(|f| f.path().extension().is_some_and(|ext| ext == "last"))
                .max_by_key(|f| f.metadata().and_then(|m| m.modified()).ok())?;
            File::open(latest.path()).ok()?
        }
        Err(_) => return None,
    };
    let record = read_header(&mut file).ok()?;
    if !key.accepts(&record.key, slot) {
        return None;
    }
    let mut samples = Vec::new();
    if play {
        let mut bytes = Vec::new();
        if file.take((LIMIT * BYTES + 1) as u64).read_to_end(&mut bytes).is_ok()
            && bytes.len().is_multiple_of(BYTES)
            && crc32(&bytes) == record.checksum
        {
            for chunk in bytes.as_chunks::<BYTES>().0 {
                let Some(sample) = Sample::decode(chunk) else {
                    samples.clear();
                    break;
                };
                if sample.time > record.seconds + 0.02 || samples.last().is_some_and(|s: &Sample| s.time >= sample.time)
                {
                    samples.clear();
                    break;
                }
                samples.push(sample);
            }
        }
    }
    Some((record, samples))
}

/// A checksum collision, unknown version or unreadable header must never replace a record.
pub(super) fn save(root: &Path, record: &Record, slot: Slot, samples: &[Sample]) -> Result<()> {
    let path = record.key.path(root, slot);
    fs::create_dir_all(record.key.directory(root))?;
    if path.try_exists()? {
        let old = read_header(&mut File::open(&path)?)?;
        ensure!(record.key.accepts(&old.key, slot), "different time trial occupies this slot");
        if matches!(slot, Slot::Best) && old.seconds <= record.seconds {
            return Ok(());
        }
    }
    ensure!(samples.len() <= LIMIT, "recording too long");
    let mut body = Vec::with_capacity(samples.len() * BYTES);
    for sample in samples {
        sample.encode(&mut body);
    }
    let mut header = record.clone();
    header.checksum = crc32(&body);
    let json = serde_json::to_vec(&header)?;
    ensure!(json.len() <= HEADER_LIMIT, "oversized setup");
    let stage = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = File::create(&stage)?;
    file.write_all(MAGIC)?;
    file.write_all(&(json.len() as u32).to_le_bytes())?;
    file.write_all(&crc32(&json).to_le_bytes())?;
    file.write_all(&json)?;
    file.write_all(&body)?;
    file.sync_all()?;
    drop(file);
    fs::rename(stage, path)?;
    Ok(())
}

#[derive(Default, Debug)]
pub(crate) struct Times {
    pub overall: Option<(f32, String)>,
    pub car: Option<f32>,
}

impl Times {
    pub fn overall_time(&self) -> Option<f32> {
        self.overall.as_ref().map(|(time, _)| *time)
    }

    pub fn track_text(&self, selected: &str) -> String {
        let mut text = time_text(self.overall_time());
        if let Some((_, car)) = &self.overall
            && !car.eq_ignore_ascii_case(selected)
        {
            let (name, _) = crate::car_names::display(car, "", &[], &crate::i18n::game);
            if name.chars().count() <= 16 {
                text.push_str("  ");
                text.push_str(&name);
            }
        }
        text
    }
    pub fn car_text(&self) -> String {
        time_text(self.car)
    }
}

pub(super) fn time_text(value: Option<f32>) -> String {
    match value {
        Some(seconds) => crate::frontend::custom_race::records::time_text(Some(seconds)),
        None => "--:--.--".into(),
    }
}

pub(crate) fn times(track: &str, laps: u32, car: &str) -> Times {
    let Some(root) = root() else { return Times::default() };
    let key = Key { track: track.into(), laps, car: car.into() };
    bests(&root, &key)
}

pub(super) fn bests(root: &Path, key: &Key) -> Times {
    let mut times = Times::default();
    let Ok(files) = fs::read_dir(key.directory(root)) else { return times };
    for file in files.flatten() {
        let path = file.path();
        if path.extension().is_none_or(|s| s != "best") {
            continue;
        }
        let Ok(mut file) = File::open(&path) else { continue };
        let Ok(record) = read_header(&mut file) else { continue };
        if record.key.track != key.track || record.key.laps != key.laps || record.key.path(root, Slot::Best) != path {
            continue;
        }
        if record.key.car.eq_ignore_ascii_case(&key.car) {
            times.car = Some(record.seconds);
        }
        if times
            .overall
            .as_ref()
            .is_none_or(|(time, car)| record.seconds < *time || (record.seconds == *time && record.key.car < *car))
        {
            times.overall = Some((record.seconds, record.key.car));
        }
    }
    times
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_cars_laps_and_slots_and_preserve_unreadable_files() {
        let root = std::env::temp_dir().join(format!("trial-{}-{:?}", std::process::id(), std::thread::current().id()));
        let mut record = Record {
            key: Key { track: "../track".into(), laps: 2, car: "one".into() },
            seconds: 80.,
            splits: vec![25.],
            look: Look { preset: None, setup: "custom".into() },
            checksum: 0,
        };
        let frames = [super::super::sample::tests::frame(0.), super::super::sample::tests::frame(1.)];
        save(&root, &record, Slot::Best, &frames).unwrap();
        let (stored, samples) = load(&root, &record.key, Slot::Best, true).unwrap();
        assert_eq!(stored.look, record.look);
        assert_eq!(stored.splits, record.splits);
        assert_eq!(samples.len(), 2);
        assert!(load(&root, &record.key, Slot::Best, false).unwrap().1.is_empty());
        record.seconds = 90.;
        save(&root, &record, Slot::Last, &[]).unwrap();
        save(&root, &record, Slot::Best, &[]).unwrap();
        assert_eq!(load(&root, &record.key, Slot::Last, true).unwrap().0.seconds, 90.);
        // The per-model last file from the earlier layout still supplies Last Run.
        fs::rename(record.key.path(&root, Slot::Last), record.key.path(&root, Slot::Best).with_extension("last"))
            .unwrap();
        record.key.car = "two".into();
        assert_eq!(load(&root, &record.key, Slot::Last, true).unwrap().0.key.car, "one");
        save(&root, &record, Slot::Last, &[]).unwrap();
        assert_eq!(load(&root, &record.key, Slot::Last, true).unwrap().0.key.car, "two");
        save(&root, &record, Slot::Best, &[]).unwrap();
        let times = bests(&root, &record.key);
        assert_eq!((times.overall_time(), times.car), (Some(80.), Some(90.)));
        record.key.laps = 1;
        assert!(bests(&root, &record.key).overall.is_none());
        record.key.laps = 2;
        let path = record.key.path(&root, Slot::Best);
        let mut bytes = fs::read(&path).unwrap();
        bytes.extend([1, 2, 3]);
        fs::write(&path, &bytes).unwrap();
        let (header, frames) = load(&root, &record.key, Slot::Best, true).unwrap();
        assert_eq!(header.seconds, 90.);
        assert!(frames.is_empty());
        for corrupt in [b"TIMETR00".as_slice(), &bytes[..12], b"TIMETR01\xff\xff\xff\xff\0\0\0\0"] {
            fs::write(&path, corrupt).unwrap();
            assert!(load(&root, &record.key, Slot::Best, true).is_none());
            assert!(save(&root, &record, Slot::Best, &[]).is_err());
            assert_eq!(fs::read(&path).unwrap(), corrupt);
        }
        fs::remove_dir_all(root).unwrap();
    }
}

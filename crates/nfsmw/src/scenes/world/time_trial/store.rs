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
        let suffix = match slot {
            Slot::Best => "best",
            Slot::Last => "last",
        };
        self.directory(root).join(format!("{:08x}.{suffix}", crc32(self.car.as_bytes())))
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
    let mut file = File::open(key.path(root, slot)).ok()?;
    let record = read_header(&mut file).ok()?;
    if &record.key != key {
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
        ensure!(old.key == record.key, "different time trial occupies this slot");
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
    pub overall: Option<f32>,
    pub car: Option<f32>,
}

impl Times {
    pub fn track_text(&self) -> String {
        time_text(self.overall)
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

fn bests(root: &Path, key: &Key) -> Times {
    let mut times = Times::default();
    let Ok(files) = fs::read_dir(key.directory(root)) else { return times };
    for file in files.flatten() {
        let path = file.path();
        if path.extension().is_none_or(|s| s != "best") {
            continue;
        }
        let Ok(mut file) = File::open(path) else { continue };
        let Ok(record) = read_header(&mut file) else { continue };
        if record.key.track != key.track || record.key.laps != key.laps {
            continue;
        }
        times.overall = Some(times.overall.map_or(record.seconds, |t| t.min(record.seconds)));
        if record.key.car.eq_ignore_ascii_case(&key.car) {
            times.car = Some(record.seconds);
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
        record.key.car = "two".into();
        save(&root, &record, Slot::Best, &[]).unwrap();
        let times = bests(&root, &record.key);
        assert_eq!((times.overall, times.car), (Some(80.), Some(90.)));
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

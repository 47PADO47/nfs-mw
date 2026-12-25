//! A folder of derived data: results that cost time to make, kept under the key of what they were made from.
//!
//! An entry is one file: the SHA-256 of the key and the content, then the content. A file that is damaged, cut short or not an entry
//! fails that check and counts as missing, so the caller makes the content again and stores it over it. Files are replaced as a whole
//! ([`replace_file`]), so programs that share a folder never see half an entry. The folder may be deleted at any time.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use sha2::{Digest, Sha256};

use crate::replace_file;

/// What an entry is found by: a SHA-256 over everything the content depends on.
pub type CacheKey = [u8; 32];

const CHECK_LEN: usize = 32;
/// How much of the key names the file. The check covers the whole key; a short name keeps deep folders within Windows' path limit.
const NAME_BYTES: usize = 16;
/// An entry used again is marked as used at most this often.
const USED_AGAIN: Duration = Duration::from_secs(24 * 60 * 60);
/// A temporary file older than this was left by a program that stopped halfway.
const LEFT_BEHIND: Duration = Duration::from_secs(60 * 60);

/// Entries in one folder that together take no more than a limit: the ones unused the longest go first.
pub struct FileCache {
    dir: PathBuf,
    limit: u64,
    /// Held while storing, so two threads do not both count the same free room.
    storing: Mutex<()>,
}

impl FileCache {
    /// The cache in `dir`, which is made when something is stored, of `limit` bytes at most.
    pub fn new(dir: impl Into<PathBuf>, limit: u64) -> Self {
        Self { dir: dir.into(), limit, storing: Mutex::new(()) }
    }

    /// The content stored under `key`. `None` when there is none, or it cannot be read or is damaged.
    pub fn get(&self, key: &CacheKey) -> Option<Vec<u8>> {
        let path = self.path(key);
        let mut file = File::open(&path).ok()?;
        let info = file.metadata().ok()?;
        if info.len() > self.limit {
            return None;
        }
        let mut stored = [0; CHECK_LEN];
        file.read_exact(&mut stored).ok()?;
        let mut content = Vec::with_capacity(usize::try_from(info.len()).ok()?.saturating_sub(CHECK_LEN));
        file.read_to_end(&mut content).ok()?;
        if stored != check(key, &[&content]) {
            return None;
        }
        if info.modified().is_ok_and(|used| is_older(used, USED_AGAIN)) {
            mark_used(&path);
        }
        Some(content)
    }

    /// Store `parts`, one after the other, under `key`, and remove old entries until all fit the limit. Content larger than the limit is
    /// not stored.
    pub fn put(&self, key: &CacheKey, parts: &[&[u8]]) -> io::Result<()> {
        let size = CHECK_LEN + parts.iter().map(|part| part.len()).sum::<usize>();
        if size as u64 > self.limit {
            return Ok(());
        }
        let mut bytes = Vec::with_capacity(size);
        bytes.extend_from_slice(&check(key, parts));
        parts.iter().for_each(|part| bytes.extend_from_slice(part));
        let _storing = self.storing.lock().unwrap_or_else(PoisonError::into_inner);
        fs::create_dir_all(&self.dir)?;
        self.make_room(size as u64)?;
        replace_file(&self.path(key), &bytes)
    }

    fn path(&self, key: &CacheKey) -> PathBuf {
        self.dir.join(hex(&key[..NAME_BYTES]))
    }

    /// Remove what a stopped program left behind and the entries unused the longest, until `size` more bytes fit. Files that are not the
    /// cache's own are neither counted nor touched.
    fn make_room(&self, size: u64) -> io::Result<()> {
        let mut entries = Vec::new();
        for file in fs::read_dir(&self.dir)?.flatten() {
            let Ok(info) = file.metadata() else { continue };
            let name = file.file_name();
            let Some(kind) = name.to_str().filter(|_| info.is_file()).and_then(kind_of) else { continue };
            let used = info.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            match kind {
                Kind::Entry => entries.push((used, info.len(), file.path())),
                Kind::Temporary if is_older(used, LEFT_BEHIND) => drop(fs::remove_file(file.path())),
                Kind::Temporary => {}
            }
        }
        let mut total: u64 = entries.iter().map(|(_, len, _)| len).sum();
        entries.sort();
        for (_, len, path) in entries {
            if total + size <= self.limit {
                break;
            }
            if fs::remove_file(path).is_ok() {
                total -= len;
            }
        }
        Ok(())
    }
}

enum Kind {
    Entry,
    Temporary,
}

/// What the file called `name` is to the cache: an entry, or the temporary file [`replace_file`] writes for one.
fn kind_of(name: &str) -> Option<Kind> {
    let (entry, rest) = name.split_at_checked(NAME_BYTES * 2)?;
    if !entry.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    match rest {
        "" => Some(Kind::Entry),
        rest => (rest.starts_with('.') && rest.ends_with(".tmp")).then_some(Kind::Temporary),
    }
}

fn check(key: &CacheKey, parts: &[&[u8]]) -> [u8; CHECK_LEN] {
    let mut hasher = Sha256::new();
    hasher.update(key);
    parts.iter().for_each(|part| hasher.update(part));
    hasher.finalize().into()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn is_older(time: SystemTime, age: Duration) -> bool {
    time.elapsed().is_ok_and(|elapsed| elapsed > age)
}

/// Best effort: in a folder that cannot be written nothing is removed either.
fn mark_used(path: &Path) {
    let _ = File::options().write(true).open(path).and_then(|file| file.set_modified(SystemTime::now()));
}

#[cfg(test)]
#[path = "cache_tests.rs"]
mod tests;

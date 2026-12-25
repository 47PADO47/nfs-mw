//! Replacing a file as a whole.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Gives `path` the content `bytes`: they go to a temporary file beside it, are flushed to the disk, and that file
/// takes the name. After a crash or a power cut at any moment `path` holds the old content or the new one, never a part.
/// The folder has to exist. A link is followed, so the file it points at is the one replaced.
pub fn replace_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    /// Tells the writes of one process apart; the process id does that for two processes.
    static WRITES: AtomicU32 = AtomicU32::new(0);
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let name = target.file_name().ok_or_else(|| io::Error::other("the path names no file"))?;
    let mut temp_name = OsString::from(name);
    temp_name.push(format!(".{}-{}.tmp", std::process::id(), WRITES.fetch_add(1, Relaxed)));
    let temp = target.with_file_name(temp_name);
    let replaced = write_flushed(&temp, bytes).and_then(|()| take_name(&temp, &target));
    if replaced.is_err() {
        // Best effort: the first error is the one to report.
        let _ = fs::remove_file(&temp);
    }
    replaced
}

/// Renames `temp` over `target`. Windows refuses that while another program (a virus scanner, a backup) has the file
/// open, mostly for a moment, so it is tried a few times.
fn take_name(temp: &Path, target: &Path) -> io::Result<()> {
    for _ in 0..4 {
        match fs::rename(temp, target) {
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            done => return done,
        }
    }
    fs::rename(temp, target)
}

fn write_flushed(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct Scratch(PathBuf);
    impl Scratch {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("save-store-replace-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn files(&self) -> usize {
            fs::read_dir(&self.0).unwrap().count()
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_file_is_created_then_replaced_and_nothing_stays_beside_it() {
        let scratch = Scratch::new("whole");
        let path = scratch.0.join("config.toml");
        replace_file(&path, b"a longer first text").unwrap();
        replace_file(&path, b"second").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
        assert_eq!(scratch.files(), 1);
    }

    #[test]
    fn a_failed_write_leaves_the_old_file_alone() {
        let scratch = Scratch::new("failed");
        // The longest name a file can have: the temporary file's longer one is refused.
        // Such a path needs the form without the 260 character limit, which this gives on Windows.
        let path = fs::canonicalize(&scratch.0).unwrap().join("c".repeat(255));
        fs::write(&path, "old").unwrap();
        assert!(replace_file(&path, b"new").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"old");
        assert_eq!(scratch.files(), 1);
    }

    #[test]
    fn a_failed_replacement_reports_it_and_removes_its_temporary_file() {
        let scratch = Scratch::new("refused");
        // A folder with a file in it cannot be replaced by a file.
        let path = scratch.0.join("config.toml");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("inside"), "old").unwrap();
        assert!(replace_file(&path, b"new").is_err());
        assert_eq!(fs::read(path.join("inside")).unwrap(), b"old");
        assert_eq!(scratch.files(), 1);
    }
}

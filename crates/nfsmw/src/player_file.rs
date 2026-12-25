//! The small files that hold what the player won, bought or picked (challenge wins, records, plates, rider gear).
//!
//! Only a file that is not there counts as empty. One with damaged content is put aside under another name, and one
//! that cannot be read now (locked by another program) is an error, so a later save never wipes what it held.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// What `parse` makes of the file at `path`; `None` when there is no file, or a damaged one that is now put aside.
/// After an error the file still stands there: do not write it.
pub(crate) fn read<T>(path: &Path, parse: impl FnOnce(&str) -> Result<T>) -> Result<Option<T>> {
    let parsed = match std::fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        // Not text at all.
        Err(error) if error.kind() == ErrorKind::InvalidData => Err(error.into()),
        Err(error) => return Err(error).with_context(|| format!("reading {}", path.display())),
    };
    match parsed {
        Ok(found) => Ok(Some(found)),
        Err(error) => {
            let aside = put_aside(path).with_context(|| format!("{} is damaged ({error:#})", path.display()))?;
            log::warn!("{} is damaged ({error:#}); it is kept as {}", path.display(), aside.display());
            Ok(None)
        }
    }
}

/// Gives the file a free name beside it: `<name>.damaged`, then `<name>.damaged-2` and so on.
fn put_aside(path: &Path) -> Result<PathBuf> {
    let name = path.file_name().context("the path names no file")?.to_string_lossy();
    let mut aside = path.with_file_name(format!("{name}.damaged"));
    let mut number = 2;
    while aside.try_exists()? {
        aside = path.with_file_name(format!("{name}.damaged-{number}"));
        number += 1;
    }
    std::fs::rename(path, &aside).context("it could not be put aside")?;
    Ok(aside)
}

/// What a [`Shared`] keeps.
pub(crate) trait Stored: Sized {
    fn parse(text: &str) -> Result<Self>;
    fn text(&self) -> String;
    /// Adds what the file holds to what the session noted before it could be read.
    fn merge(&mut self, file: Self);
}

/// The session's copy of a file, read on first use. While the file cannot be read the session goes on with what it
/// noted itself and writes nothing; it tries again at each use.
pub(crate) struct Shared<T> {
    data: T,
    read: bool,
    unsaved: bool,
    warned: bool,
}

impl<T: Stored> Shared<T> {
    pub const fn new(empty: T) -> Self {
        Self { data: empty, read: false, unsaved: false, warned: false }
    }

    pub fn view(&mut self, path: impl FnOnce() -> Option<PathBuf>) -> &T {
        if !self.read {
            self.sync(path());
        }
        &self.data
    }

    /// Lets `edit` change the data and, when it says it did, writes the file.
    pub fn change(&mut self, path: impl FnOnce() -> Option<PathBuf>, edit: impl FnOnce(&mut T) -> bool) {
        let path = path();
        if !self.read {
            self.sync(path.clone());
        }
        if edit(&mut self.data) {
            self.unsaved = true;
            self.sync(path);
        }
    }

    /// Reads the file if that has not worked yet, then writes what is not saved.
    fn sync(&mut self, path: Option<PathBuf>) {
        // Without a folder for the player everything stays in memory.
        let Some(path) = path else { return self.read = true };
        if let Err(error) = self.try_sync(&path)
            && !std::mem::replace(&mut self.warned, true)
        {
            log::warn!("{}: not saved yet, the game keeps trying: {error:#}", path.display());
        }
    }

    fn try_sync(&mut self, path: &Path) -> Result<()> {
        if !self.read {
            if let Some(file) = read(path, T::parse)? {
                self.data.merge(file);
            }
            self.read = true;
        }
        if self.unsaved {
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder)?;
            }
            save_store::replace_file(path, self.data.text().as_bytes())?;
            self.unsaved = false;
        }
        self.warned = false;
        Ok(())
    }
}

#[cfg(test)]
#[path = "player_file_tests.rs"]
mod tests;

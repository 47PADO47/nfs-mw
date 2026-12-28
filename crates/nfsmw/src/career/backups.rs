//! The last few older copies of each career, made when it is loaded, so a damaged or overwritten one can be put back.
//!
//! They lie in `<root>/<alias>/backups/<number>`, the highest number being the newest. Each has the shape of the
//! career's own folder (the profile file and `mods`), so putting one back is copying its content over that folder. The
//! profile list does not show them.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::ProfileDir;
use super::io::{BACKUP_DIR, MOD_DATA_DIR};

/// How many copies stay.
const KEPT: usize = 3;
/// The name of a copy while it is being made.
const UNFINISHED: &str = "unfinished";

impl ProfileDir {
    pub(super) fn backup_dir(&self, alias: &str) -> PathBuf {
        // The profile file already occupies this name for a player called Backups.
        let name = match alias.trim_end_matches(['.', ' ']).eq_ignore_ascii_case(BACKUP_DIR) {
            true => "profile-backups",
            false => BACKUP_DIR,
        };
        self.root().join(alias).join(name)
    }

    /// Copies the career of `alias` as it is on the disk, unless the newest copy is the same, and drops the oldest
    /// copies. A failure is logged: it must not stop the career from loading.
    pub fn back_up(&self, alias: &str) {
        if let Err(error) = self.try_back_up(alias) {
            log::warn!("no backup made of the career {alias}: {error:#}");
        }
    }

    /// The folder of the newest copy.
    pub(super) fn newest_backup(&self, alias: &str) -> Option<PathBuf> {
        let backups = self.backup_dir(alias);
        let newest = numbers(&backups).ok()?.pop()?;
        Some(folder(&backups, newest))
    }

    fn try_back_up(&self, alias: &str) -> Result<()> {
        // A profile loaded from the original game's folder has none here until it is saved.
        if !self.path(alias).is_file() {
            return Ok(());
        }
        let career = self.root().join(alias);
        let now = content(&career, alias)?;
        let backups = self.backup_dir(alias);
        let mut all = numbers(&backups)?;
        if let Some(newest) = all.last()
            && content(&folder(&backups, *newest), alias)? == now
        {
            return Ok(());
        }
        let unfinished = backups.join(UNFINISHED);
        if unfinished.exists() {
            fs::remove_dir_all(&unfinished)?;
        }
        for (name, bytes) in &now {
            let file = unfinished.join(name);
            fs::create_dir_all(file.parent().context("a file without a folder")?)?;
            save_store::replace_file(&file, bytes)?;
        }
        let next = all.last().map_or(1, |newest| newest + 1);
        fs::rename(&unfinished, folder(&backups, next))?;
        all.push(next);
        for old in &all[..all.len().saturating_sub(KEPT)] {
            fs::remove_dir_all(folder(&backups, *old))?;
        }
        Ok(())
    }
}

fn folder(backups: &Path, number: u32) -> PathBuf {
    backups.join(format!("{number:04}"))
}

/// The numbers of the copies, the oldest first.
fn numbers(backups: &Path) -> Result<Vec<u32>> {
    let entries = match fs::read_dir(backups) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut numbers = Vec::new();
    for entry in entries {
        let name = entry?.file_name();
        // Only names this module gives, so nothing else in the folder is ever removed.
        let number = name.to_str().and_then(|name| name.parse::<u32>().ok());
        numbers.extend(number.filter(|number| folder(backups, *number).file_name() == Some(name.as_os_str())));
    }
    numbers.sort_unstable();
    Ok(numbers)
}

/// The profile file and the files of the mod data in `folder`, by their path inside it.
fn content(folder: &Path, alias: &str) -> Result<BTreeMap<PathBuf, Vec<u8>>> {
    let mut files = BTreeMap::from([(PathBuf::from(alias), fs::read(folder.join(alias))?)]);
    let entries = match fs::read_dir(folder.join(MOD_DATA_DIR)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(files),
        Err(error) => return Err(error.into()),
    };
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            files.insert(Path::new(MOD_DATA_DIR).join(entry.file_name()), fs::read(entry.path())?);
        }
    }
    Ok(files)
}

#[cfg(test)]
#[path = "backups_tests.rs"]
mod tests;

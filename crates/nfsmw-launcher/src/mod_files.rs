//! Adding a mod from a folder or a zip archive, and taking one away.
//!
//! An archive is someone else's: names that lead out of the mod's folder are refused, links are refused, the size is limited, and a new
//! mod is unpacked beside the mods folder and moved in only when it is whole. A mod whose folder is a link (a junction) loses only the
//! link; what it leads to is never touched. A real folder goes to the recycle bin.

use crate::i18n::t;
use std::fs::File;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use blackbox_modding::host::{MANIFEST_FILE, Manifest, parse};
use nfsmw_config::modding::policy::GAME_ID;
use zip::ZipArchive;

use crate::import::pour;
use crate::job::Progress;
use crate::library::link;
use crate::safe_path;

const MOST_FILES: usize = 100_000;
const MOST_BYTES: u64 = 30 * 1024 * 1024 * 1024;
const MOST_MANIFEST_BYTES: u64 = 1024 * 1024;

/// A mod that can be added.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// The folder or archive the player picked.
    pub from: PathBuf,
    /// The mod's folder in it: a path for a folder, the start of the names for an archive.
    inner: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub about: String,
    pub has_code: bool,
    pub manifest: Box<Manifest>,
}

impl Found {
    fn new(from: &Path, inner: &str, manifest: Manifest) -> Result<Self> {
        ensure!(manifest.games.supports(GAME_ID), t!("mod-other-game", name = manifest.name.as_str()));
        Ok(Self {
            from: from.to_path_buf(),
            inner: inner.to_owned(),
            manifest: Box::new(manifest.clone()),
            id: manifest.id,
            name: manifest.name,
            version: manifest.version.to_string(),
            about: manifest.description.unwrap_or_default(),
            has_code: manifest.library.file_for(std::env::consts::OS).is_some(),
        })
    }
}

/// The mods in the folder or archive the player picked. Nothing is copied yet.
pub fn look(picked: &Path) -> Result<Vec<Found>> {
    let found = match picked.is_dir() {
        true => look_in_folder(picked)?,
        false => look_in_archive(picked)?,
    };
    ensure!(
        !found.is_empty(),
        t!("mod-none-here", name = picked.file_name().unwrap_or_default().to_string_lossy().into_owned())
    );
    Ok(found)
}

fn look_in_folder(picked: &Path) -> Result<Vec<Found>> {
    let dirs = std::iter::once(picked.to_path_buf()).chain(crate::game_files::subfolders(picked));
    let mut found = Vec::new();
    for dir in dirs.filter(|dir| dir.join(MANIFEST_FILE).is_file()) {
        ensure!(dir.join(MANIFEST_FILE).metadata()?.len() <= MOST_MANIFEST_BYTES, "the manifest is too large");
        let text = std::fs::read_to_string(dir.join(MANIFEST_FILE))?;
        let manifest =
            parse(&text).with_context(|| t!("mod-file-wrong", path = dir.join(MANIFEST_FILE).display().to_string()))?;
        found.push(Found::new(&dir, "", manifest)?);
    }
    Ok(found)
}

fn look_in_archive(picked: &Path) -> Result<Vec<Found>> {
    let extension = picked.extension().unwrap_or_default().to_ascii_lowercase();
    if extension == "7z" || extension == "rar" {
        bail!(t!("mod-only-zip"));
    }
    let mut archive = ZipArchive::new(File::open(picked)?).with_context(|| t!("mod-not-zip"))?;
    ensure!(archive.len() <= MOST_FILES, t!("mod-archive-many"));
    let mut found = Vec::new();
    for index in 0..archive.len() {
        let file = archive.by_index_raw(index)?;
        let name = file.name()?.replace('\\', "/");
        let Some(inner) = name.strip_suffix(MANIFEST_FILE).filter(|inner| inner.is_empty() || inner.ends_with('/'))
        else {
            continue;
        };
        ensure!(!file.encrypted(), t!("mod-archive-locked"));
        ensure!(file.size() <= MOST_MANIFEST_BYTES, t!("mod-manifest-huge"));
        drop(file);
        let mut text = String::new();
        std::io::Read::read_to_string(
            &mut std::io::Read::take(archive.by_index(index)?, MOST_MANIFEST_BYTES),
            &mut text,
        )?;
        file_is_first_level(inner)?;
        ensure!(safe_path::relative(&name).is_some(), "unsafe manifest path");
        found.push(Found::new(picked, inner, parse(&text).with_context(|| t!("mod-manifest-wrong"))?)?);
    }
    Ok(found)
}

/// A mod inside a mod's own files is not one to add.
fn file_is_first_level(inner: &str) -> Result<()> {
    ensure!(inner.matches('/').count() <= 2, t!("mod-too-deep"));
    Ok(())
}

/// Copy `found` into the folder `mods`. Keep the previous copy outside discovery.
pub fn add(found: &Found, mods: &Path, progress: &Progress) -> Result<PathBuf> {
    add_reviewed(found, mods, progress, None)
}

pub fn add_reviewed(
    found: &Found,
    mods: &Path,
    progress: &Progress,
    source: Option<&crate::sources::Install>,
) -> Result<PathBuf> {
    std::fs::create_dir_all(mods).with_context(|| format!("making {}", mods.display()))?;
    let own = std::fs::canonicalize(mods)?;
    ensure!(!std::fs::canonicalize(&found.from)?.starts_with(&own), t!("mod-already-there"));
    // The id is checked by the manifest reader: lower-case letters, digits, dots and dashes. It must be a folder name too.
    safe_path::relative(&found.id).with_context(|| t!("mod-bad-id"))?;
    ensure!(!own.starts_with(std::fs::canonicalize(&found.from)?), t!("mod-pick-outside"));
    let name = own.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let arriving = own.with_file_name(format!("{name}.arriving-{}", std::process::id()));
    std::fs::create_dir(&arriving).with_context(|| format!("making {}", arriving.display()))?;
    let result = unpack(found, &arriving, progress).and_then(|()| {
        ensure!(!progress.stopped(), "stopped");
        crate::versions::install(&own, &arriving, found, progress, source)
    });
    if result.is_err() {
        // Only the folder this run made.
        let _ = std::fs::remove_dir_all(&arriving);
    }
    result
}

fn unpack(found: &Found, to: &Path, progress: &Progress) -> Result<()> {
    match found.from.is_dir() {
        true => copy_folder(&found.from, to, progress),
        false => copy_archive(found, to, progress),
    }
}

pub(crate) fn copy_folder(from: &Path, to: &Path, progress: &Progress) -> Result<()> {
    let mut files = Vec::new();
    let mut entries = 0usize;
    let mut folders = vec![PathBuf::new()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(from.join(&folder))? {
            let entry = entry?;
            let (kind, name) = (entry.file_type()?, folder.join(entry.file_name()));
            ensure!(!kind.is_symlink(), "{} is a link; a mod to add must hold its own files", name.display());
            ensure!(kind.is_file() || kind.is_dir(), t!("mod-folder-special"));
            match kind.is_dir() {
                true => folders.push(name),
                false => files.push((name, entry.metadata()?.len())),
            }
            entries += 1;
            ensure!(entries <= MOST_FILES, t!("mod-folder-many"));
        }
    }
    let total = files.iter().fold(0u64, |sum, (_, size)| sum.saturating_add(*size));
    ensure!(total <= MOST_BYTES, t!("mod-folder-large"));
    progress.set_total(total);
    for (name, size) in files {
        let target = to.join(&name);
        std::fs::create_dir_all(target.parent().unwrap_or(to))?;
        pour(File::open(from.join(&name))?, &target, size, progress).with_context(|| name.display().to_string())?;
    }
    Ok(())
}

fn copy_archive(found: &Found, to: &Path, progress: &Progress) -> Result<()> {
    let mut archive = ZipArchive::new(File::open(&found.from)?)?;
    ensure!(archive.len() <= MOST_FILES, t!("mod-many-entries"));
    let mut files = Vec::new();
    let mut total = 0u64;
    for index in 0..archive.len() {
        let file = archive.by_index_raw(index)?;
        let name = file.name()?.replace('\\', "/");
        ensure!(!file.is_symlink() && !file.encrypted(), t!("mod-archive-link"));
        ensure!(safe_path::relative(&name).is_some(), t!("mod-archive-path", name = format!("{name:?}")));
        let Some(rest) = name.strip_prefix(&found.inner).filter(|rest| !rest.is_empty()) else { continue };
        if file.is_dir() {
            continue;
        }

        let path = safe_path::relative(rest).with_context(|| t!("mod-archive-name", name = format!("{name:?}")))?;
        total = total.saturating_add(file.size());
        files.push((index, path, file.size()));
    }
    ensure!(total <= MOST_BYTES, t!("mod-archive-large"));
    progress.set_total(total);
    for (index, path, size) in files {
        let target = to.join(&path);
        std::fs::create_dir_all(target.parent().unwrap_or(to))?;
        pour(archive.by_index(index)?, &target, size, progress).with_context(|| path.display().to_string())?;
    }
    Ok(())
}

/// Take the mod's folder away: only the link when it is one, else to the recycle bin.
pub fn remove(dir: &Path) -> Result<()> {
    if link(dir).is_some() {
        // Removes the link itself and fails on a folder that has files.
        return unlink(dir).with_context(|| format!("removing the link {}", dir.display()));
    }
    ensure!(dir.join(MANIFEST_FILE).is_file(), t!("mod-not-a-folder", path = dir.display().to_string()));
    recycle(dir)
}

#[cfg(windows)]
fn unlink(dir: &Path) -> std::io::Result<()> {
    std::fs::remove_dir(dir)
}

#[cfg(not(windows))]
fn unlink(dir: &Path) -> std::io::Result<()> {
    std::fs::remove_file(dir)
}

/// Windows' own recycle bin, through the .NET class PowerShell has. The path goes as a variable, so its characters mean nothing.
#[cfg(windows)]
fn recycle(dir: &Path) -> Result<()> {
    const SCRIPT: &str = "$ErrorActionPreference = 'Stop'; Add-Type -AssemblyName Microsoft.VisualBasic; \
        [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory($env:NFSMW_REMOVE, 'OnlyErrorDialogs', 'SendToRecycleBin')";
    // The class does not take the long form of a path (`\\?\C:\...`).
    let plain = dir.to_string_lossy().trim_start_matches(r"\\?\").to_owned();
    let mut command = std::process::Command::new("powershell.exe");
    command.args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT]).env("NFSMW_REMOVE", plain);
    let done =
        crate::play::without_terminal(&mut command).output().context("starting PowerShell for the recycle bin")?;
    ensure!(!dir.exists(), t!("mod-recycle-failed", error = String::from_utf8_lossy(&done.stderr).trim().to_owned()));
    Ok(())
}

/// Elsewhere the folder is set aside next to the mods folder, for the player to delete.
#[cfg(not(windows))]
fn recycle(dir: &Path) -> Result<()> {
    let mods = dir.parent().context("the mod has no folder around it")?;
    let aside = mods.with_file_name("removed-mods");
    std::fs::create_dir_all(&aside)?;
    let name = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let free = (0..1000).map(|n| aside.join(format!("{name}.{n}"))).find(|path| !path.exists());
    std::fs::rename(dir, free.context("too many removed copies")?).context("setting the mod aside")
}

#[cfg(test)]
#[path = "mod_files_tests.rs"]
mod tests;

//! Keep earlier copies beside the mods root. Nothing in that history is discovered as a mod.
//! Restoring a copy goes through the same review, staging and validation as adding it.

use crate::i18n::t;
use crate::{mod_files::Found, safe_path};
use anyhow::{Context, Result, bail, ensure};
use blackbox_modding::host::{MANIFEST_FILE, Manifest, config, parse};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(crate) fn read(dir: &Path) -> Result<Manifest> {
    let file = dir.join(MANIFEST_FILE);
    ensure!(file.metadata()?.len() <= 1024 * 1024, "manifest too large");
    Ok(parse(&fs::read_to_string(file)?)?)
}

pub fn compare(dir: &Path, found: &Found) -> Result<String> {
    let current = read(dir)?;
    ensure!(current.id == found.id, "the installed mod changed");
    let version = current.version.to_string();
    Ok(match found.manifest.version.cmp_precedence(&current.version) {
        std::cmp::Ordering::Less => t!("mod-version-older", version = version),
        std::cmp::Ordering::Equal => t!("mod-version-same", version = version),
        std::cmp::Ordering::Greater => t!("mod-version-newer", version = version),
    })
}

fn history(root: &Path, id: &str) -> Result<PathBuf> {
    ensure!(
        safe_path::relative(id).is_some() && blackbox_modding::host::manifest::is_valid_id(id),
        "invalid folder name"
    );
    let mut name = root.file_name().context("choose a mods folder below the drive root")?.to_os_string();
    name.push(format!(".previous-{id}"));
    Ok(root.with_file_name(name))
}

fn slots(dir: &Path) -> Result<Vec<u64>> {
    ensure!(dir.symlink_metadata()?.is_dir() && !dir.is_symlink(), "the history folder must not be a link");
    let mut numbers = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if let Ok(number) = entry.file_name().to_string_lossy().parse::<u64>() {
            numbers.push(number);
        }
    }
    numbers.sort_unstable_by(|a, b| b.cmp(a));
    Ok(numbers)
}

pub fn previous(dir: &Path, id: &str) -> Option<PathBuf> {
    let history = history(&dir.parent()?.canonicalize().ok()?, id).ok()?;
    for number in slots(&history).ok()? {
        let slot = history.join(number.to_string());
        let copy = slot.join("mod");
        if !slot.is_symlink() && !copy.is_symlink() && read(&copy).is_ok_and(|manifest| manifest.id == id) {
            return Some(copy);
        }
    }
    None
}

/// Preserve the mod-local settings as well as the profile's switches and values (which are never rewritten).
fn carry_config(before: &Path, old: &Manifest, staged: &Path, new: &Manifest) -> Result<()> {
    let Some(text) = config::read_file(before, old.config.as_deref())? else {
        return Ok(());
    };
    let name = new.config.as_deref().unwrap_or(config::DEFAULT_FILE);
    let rel = safe_path::relative(name).context("unsafe settings file")?;
    ensure!(
        !name.eq_ignore_ascii_case(MANIFEST_FILE) && name.to_ascii_lowercase().ends_with(".toml"),
        "cannot safely carry settings to {name}"
    );
    let target = staged.join(rel);
    fs::create_dir_all(target.parent().context("missing settings folder")?)?;
    fs::write(target, text).context("keeping local mod settings")
}

pub fn install(
    root: &Path,
    staged: &Path,
    found: &Found,
    progress: &crate::job::Progress,
    source: Option<&crate::sources::Install>,
) -> Result<PathBuf> {
    let incoming = read(staged)?;
    ensure!(incoming == *found.manifest, t!("versions-mod-changed"));
    if let Some(file) = incoming.library.file_for(std::env::consts::OS) {
        ensure!(staged.join(file).is_file(), t!("versions-library-missing", file = file.to_string()));
    }
    let mut existing = None;
    for entry in fs::read_dir(root)? {
        let path = entry?.path();
        if let Ok(old) = read(&path)
            && old.id == incoming.id
        {
            ensure!(existing.is_none(), t!("versions-duplicate-id", id = incoming.id.as_str()));
            existing = Some((path, old));
        }
    }
    let Some((before, old)) = existing else {
        let target = root.join(safe_path::relative(&incoming.id).context("unsafe mod id")?);
        ensure!(
            matches!(target.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound),
            t!("versions-in-the-way", path = target.display().to_string())
        );
        if let Some(request) = source {
            request.approve(staged, None, progress)?;
        }
        fs::rename(staged, &target).context("putting the mod in place")?;
        if let Some(alt) = source.and_then(|request| request.alternative.as_ref())
            && let Err(error) = alt.activate(&incoming.id)
        {
            fs::rename(&target, staged).with_context(|| format!("Could not undo installation after {error}"))?;
            return Err(error.context(t!("versions-switch-failed")));
        }
        return Ok(target);
    };
    carry_config(&before, &old, staged, &incoming)?;
    ensure!(read(staged)? == incoming, "the settings path would change the manifest");
    if let Some(request) = source {
        request.approve(staged, Some((&before, &old)), progress)?;
    }
    let history = history(root, &incoming.id)?;
    match fs::create_dir(&history) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e.into()),
    }
    let number = slots(&history)?.first().copied().unwrap_or_default().checked_add(1).context("too many backups")?;
    let slot = history.join(number.to_string());
    fs::create_dir(&slot).context("reserving a new backup")?;
    let backup = slot.join("mod");
    if before.symlink_metadata()?.is_symlink() {
        // Never mutate the source of a junction. Take an independent snapshot before moving the link itself.
        let partial = slot.join("copying");
        fs::create_dir(&partial)?;
        let copied = crate::mod_files::copy_folder(&before, &partial, progress).and_then(|()| {
            ensure!(read(&partial)? == old, "linked mod changed during backup");
            ensure!(!progress.stopped(), "stopped");
            fs::rename(&partial, &backup)?;
            Ok(())
        });
        if let Err(error) = copied {
            let _ = fs::remove_dir_all(&partial);
            return Err(error.context("backing up the linked mod"));
        }
        swap(&before, staged, &slot.join("link"))?;
        return Ok(before);
    }
    swap(&before, staged, &backup)?;
    Ok(before)
}

fn swap(before: &Path, staged: &Path, backup: &Path) -> Result<()> {
    fs::rename(before, backup).context("keeping the old copy")?;
    if let Err(error) = fs::rename(staged, before) {
        if let Err(rollback) = fs::rename(backup, before) {
            bail!(t!(
                "versions-lost",
                error = error.to_string(),
                rollback = rollback.to_string(),
                path = backup.display().to_string()
            ));
        }
        bail!(t!("versions-restored", error = error.to_string()));
    }
    Ok(())
}

#[test]
fn failed_publish_restores_the_original() {
    let place = crate::library::tests::Place::new("rollback");
    let before = place.mods().join("old");
    fs::create_dir(&before).unwrap();
    fs::write(before.join("mine"), "unchanged").unwrap();
    let backup = place.0.join("backup");
    assert!(swap(&before, &place.0.join("missing"), &backup).is_err());
    assert_eq!(fs::read_to_string(before.join("mine")).unwrap(), "unchanged");
    assert!(!backup.exists());
}

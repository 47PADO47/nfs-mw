//! Copying the game out of the player's own PC discs, from the images (`.iso`) they made of them. The files are either plain on the disc
//! or in ordinary zip archives, as on the retail discs. Another installer is not opened: the player then installs the game as usual and
//! picks the folder.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use disc_image::{Entry, Image, Section};
use nfsmw_data::game::SPEC;
use zip::ZipArchive;

use crate::job::Progress;
use crate::safe_path;

/// The name of the folder the game is copied to, inside the one the player picks.
pub const FOLDER: &str = "Need for Speed Most Wanted";
/// No PC copy of the game is larger; an archive that claims more is not one.
const MOST_BYTES: u64 = 40 * 1024 * 1024 * 1024;

/// One file to copy: where it comes from and its path in the game's folder.
struct Item {
    from: Source,
    to: PathBuf,
    size: u64,
}

enum Source {
    /// A file on image `image`.
    Plain { image: usize, entry: Entry },
    /// A file in archive `archive`.
    Zipped { archive: usize, index: usize },
}

/// Copy the game out of `images` to a new folder in `into`, and return that folder. Nothing is left behind when it fails.
pub fn run(images: &[PathBuf], into: &Path, progress: &Progress) -> Result<PathBuf> {
    let target = into.join(FOLDER);
    ensure!(
        !target.exists(),
        "{} is already there. Pick another place, or pick that folder as the game.",
        target.display()
    );
    let discs: Vec<Image> =
        images.iter().map(|path| Image::open(path).with_context(|| file_name(path))).collect::<Result<_>>()?;
    refuse_consoles(&discs)?;
    let mut archives = open_archives(&discs)?;
    let items = plan(&discs, &mut archives)?;
    let total: u64 = items.iter().map(|item| item.size).sum();
    ensure!(total <= MOST_BYTES, "these discs hold more than the game ever did, so they are not copied");
    progress.set_total(total);

    let partial = into.join(format!("{FOLDER}.partial"));
    ensure!(!partial.exists(), "{} is left from an earlier try. Delete it and try again.", partial.display());
    let copied = copy(&discs, &mut archives, &items, &partial, progress)
        .and_then(|()| std::fs::rename(&partial, &target).context("putting the copied folder in place"));
    if let Err(error) = copied {
        // Only the folder this run made.
        let _ = std::fs::remove_dir_all(&partial);
        return Err(error);
    }
    Ok(target)
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

fn refuse_consoles(discs: &[Image]) -> Result<()> {
    for disc in discs {
        let has = |name: &str| disc.files().iter().any(|entry| entry.path.eq_ignore_ascii_case(name));
        let console = match disc.volume().to_ascii_uppercase() {
            volume if volume.contains("XBOX") => Some("the Xbox"),
            _ if has("SYSTEM.CNF") => Some("the PlayStation 2"),
            _ => None,
        };
        if let Some(console) = console {
            bail!("{} is a disc for {console}. The game needs the files of the PC version.", file_name(disc.path()));
        }
    }
    Ok(())
}

fn open_archives(discs: &[Image]) -> Result<Vec<ZipArchive<Section>>> {
    let mut out = Vec::new();
    for disc in discs {
        for entry in disc.files().iter().filter(|entry| entry.path.to_ascii_lowercase().ends_with(".zip")) {
            // A small archive of the installer may be anything; only one that opens counts.
            if let Ok(archive) = ZipArchive::new(disc.read(entry)?) {
                out.push(archive);
            }
        }
    }
    Ok(out)
}

/// The folder in `paths` the game is in ("" for the top), told by its first required file.
fn game_folder<'a>(paths: impl Iterator<Item = &'a str>) -> Option<String> {
    let mark = SPEC.required_files[0].to_ascii_lowercase();
    paths.map(|path| path.replace('\\', "/")).find_map(|path| {
        let folder = path.len().checked_sub(mark.len())?;
        let is_mark = path.to_ascii_lowercase().ends_with(&mark) && (folder == 0 || path[..folder].ends_with('/'));
        is_mark.then(|| path[..folder].to_owned())
    })
}

/// Which files to copy: the game's folder on a disc, else the archives that together hold the game.
fn plan(discs: &[Image], archives: &mut [ZipArchive<Section>]) -> Result<Vec<Item>> {
    let mut items = Vec::new();
    let mut taken = BTreeSet::new();
    let all = || discs.iter().flat_map(Image::files).map(|entry| entry.path.as_str());
    if let Some(folder) = game_folder(all()) {
        for (image, disc) in discs.iter().enumerate() {
            for entry in disc.files() {
                let Some(rest) = entry.path.strip_prefix(&folder) else { continue };
                let from = Source::Plain { image, entry: entry.clone() };
                add(&mut items, &mut taken, from, rest, entry.size)?;
            }
        }
        return checked(items, &taken);
    }
    let mut folder = None;
    for archive in archives.iter() {
        let names: Vec<String> = archive.file_names().filter_map(|name| Some(name.ok()?.into_owned())).collect();
        folder = folder.or_else(|| game_folder(names.iter().map(String::as_str)));
    }
    let Some(folder) = folder else {
        bail!(
            "the game's files are not on this disc in a form the launcher can copy. If the game came on more discs, pick all \
             images together. Otherwise install the game from the disc first, then pick the folder it was installed to."
        );
    };
    for (number, archive) in archives.iter_mut().enumerate() {
        for index in 0..archive.len() {
            let file = archive.by_index_raw(index)?;
            if file.is_dir() {
                continue;
            }
            ensure!(
                !file.encrypted(),
                "the files on this disc are locked with a password. Install the game from the disc first."
            );
            let name = file.name()?.replace('\\', "/");
            let Some(rest) = name.strip_prefix(&folder) else { continue };
            add(&mut items, &mut taken, Source::Zipped { archive: number, index }, rest, file.size())?;
        }
    }
    checked(items, &taken)
}

/// Add a file, unless an earlier disc had it already.
fn add(items: &mut Vec<Item>, taken: &mut BTreeSet<String>, from: Source, name: &str, size: u64) -> Result<()> {
    let to =
        safe_path::relative(name).with_context(|| format!("the name {name:?} on the disc is not a plain file name"))?;
    if taken.insert(to.to_string_lossy().to_ascii_lowercase().replace('\\', "/")) {
        items.push(Item { from, to, size });
    }
    Ok(())
}

fn checked(items: Vec<Item>, taken: &BTreeSet<String>) -> Result<Vec<Item>> {
    let missing: Vec<&str> =
        SPEC.required_files.iter().copied().filter(|file| !taken.contains(&file.to_ascii_lowercase())).collect();
    ensure!(
        missing.is_empty(),
        "not all of the game is on the picked discs; missing: {}. If the game came on more discs, pick all images together.",
        missing.join(", ")
    );
    Ok(items)
}

fn copy(
    discs: &[Image],
    archives: &mut [ZipArchive<Section>],
    items: &[Item],
    folder: &Path,
    progress: &Progress,
) -> Result<()> {
    for item in items {
        let to = folder.join(&item.to);
        std::fs::create_dir_all(to.parent().unwrap_or(folder)).context("making the folder")?;
        let named = || format!("copying {}", item.to.display());
        match &item.from {
            Source::Plain { image, entry } => pour(discs[*image].read(entry)?, &to, item.size, progress),
            Source::Zipped { archive, index } => pour(archives[*archive].by_index(*index)?, &to, item.size, progress),
        }
        .with_context(named)?;
    }
    Ok(())
}

/// Write `from` to the new file `to`. More than `size` bytes is an error: the archive lied about what is in it.
pub fn pour(mut from: impl Read, to: &Path, size: u64, progress: &Progress) -> Result<()> {
    let mut file = File::create_new(to)?;
    let mut buffer = vec![0u8; 1 << 20];
    let mut left = size;
    loop {
        ensure!(!progress.stopped(), "stopped");
        let read = from.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        left = left.checked_sub(read as u64).context("the file is larger than the disc says")?;
        file.write_all(&buffer[..read])?;
        progress.add(read as u64);
    }
    ensure!(left == 0, "the file is cut short");
    Ok(())
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;

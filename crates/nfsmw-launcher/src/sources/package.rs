//! Download into a private file, verify before opening the ZIP, then use the regular staged import.
//! A source is recorded inside the installation so it also travels with the backup and restore.

use anyhow::{Context, Result, ensure};
use blackbox_modding::host::{MANIFEST_FILE, Manifest};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};
use zip::ZipArchive;

use super::{Entry, MIB, Repo, Snapshot, net};
use crate::{job::Progress, mod_files, safe_path};

const MARKER: &str = ".nfsmw-source";
const MAX_FILES: usize = 10_000;
const MAX_UNPACKED: u64 = 1024 * MIB;
const CODE: &str = "Contains program code, install by hand.";

pub fn origin(dir: &Path) -> Option<String> {
    let file = dir.join(MARKER);
    let meta = file.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 512 {
        return None;
    }
    Repo::parse(&fs::read_to_string(file).ok()?).ok().map(|repo| repo.slug)
}

#[derive(Clone, Debug)]
pub struct Install {
    pub snapshot: Snapshot,
    pub entry: Entry,
    pub root: PathBuf,
    /// Version and source shown to the player when they authorized replacement.
    pub alternative: Option<super::Alternative>,
    pub previous: Option<(String, Option<String>)>,
}

fn native(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.contains(".so.")
        || [".dll", ".exe", ".so", ".asi", ".dylib", ".scr", ".com", ".bat", ".cmd", ".ps1", ".msi"]
            .iter()
            .any(|suffix| name.ends_with(suffix))
}

fn inspect(folder: &Path, progress: &Progress) -> Result<()> {
    for entry in fs::read_dir(folder)? {
        net::check(progress)?;
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        ensure!(!kind.is_symlink(), "Links are not accepted");
        if kind.is_dir() {
            inspect(&path, progress)?;
            continue;
        }
        ensure!(kind.is_file() && !native(&entry.file_name().to_string_lossy()), "{CODE}");
        let mut bytes = [0u8; 4];
        let mut file = File::open(&path)?;
        let n = file.metadata()?.len().min(4) as usize;
        file.read_exact(&mut bytes[..n])?;
        ensure!(
            !bytes.starts_with(b"MZ")
                && &bytes != b"\x7fELF"
                && !matches!(u32::from_be_bytes(bytes), 0xfeedface | 0xfeedfacf | 0xcefaedfe | 0xcffaedfe),
            "{CODE}"
        );
    }
    Ok(())
}

impl Install {
    fn download(&self, source: &dyn net::Fetch, progress: &Progress, output: &mut File) -> Result<()> {
        let item = &self.entry;
        item.check()?;
        ensure!(!item.blocked(), "{CODE}");
        net::check(progress)?;
        let (url, asset) = match &item.release {
            Some(release) => (
                format!(
                    "https://github.com/{}/releases/download/{}/{}",
                    self.snapshot.repo.slug, release.tag, release.asset
                ),
                true,
            ),
            None => (self.snapshot.raw(item.package.as_deref().context("Missing ZIP path")?), false),
        };
        let mut body = source.open(&url, asset)?;
        progress.set_total(item.size);
        let mut remaining = item.size;
        let mut hash = Sha256::new();
        let mut buf = vec![0u8; 65536];
        loop {
            net::check(progress)?;
            let n = body.read(&mut buf)?;
            if n == 0 {
                break;
            }
            remaining = remaining.checked_sub(n as u64).context("Download exceeds its declared size")?;
            hash.update(&buf[..n]);
            output.write_all(&buf[..n])?;
            progress.add(n as u64);
        }
        ensure!(remaining == 0, "Download was cut short");
        ensure!(
            format!("{:x}", hash.finalize()).eq_ignore_ascii_case(&item.sha256),
            "SHA-256 mismatch. Nothing installed."
        );
        output.flush()?;
        Ok(())
    }

    /// The archive must have exactly one top-level mod folder. Check every entry, including ones outside it.
    fn contents(&self, path: &Path, progress: &Progress) -> Result<mod_files::Found> {
        let mut zip = ZipArchive::new(File::open(path)?)?;
        ensure!(zip.len() <= MAX_FILES, "Too many files");
        let mut expanded = 0u64;
        let mut root = None;
        let mut manifests = 0usize;
        for i in 0..zip.len() {
            net::check(progress)?;
            let file = zip.by_index_raw(i)?;
            let raw = file.name()?.replace('\\', "/");
            let rel = safe_path::relative(&raw).context("Unsafe archive path")?;
            ensure!(rel.components().count() <= 24 && raw.len() <= 600, "Path too deep");
            ensure!(!file.is_symlink() && !file.encrypted(), "Links and encrypted files are not allowed");
            ensure!(!native(&raw), "{CODE}");
            let top = rel.components().next().context("Missing mod folder")?.as_os_str();
            ensure!(root.get_or_insert_with(|| top.to_owned()).as_os_str() == top, "Expected one mod folder");
            if file.is_dir() {
                continue;
            }
            ensure!(rel.components().count() >= 2, "Expected files under one mod folder");
            if rel.file_name().is_some_and(|s| s.eq_ignore_ascii_case(MANIFEST_FILE)) {
                manifests += 1;
                ensure!(rel.components().count() == 2, "Nested mod manifest");
            }
            expanded = expanded.saturating_add(file.size());
            ensure!(expanded <= MAX_UNPACKED, "Expanded package exceeds 1 GiB");
        }
        ensure!(manifests == 1, "Expected one manifest");
        let mut found = mod_files::look(path)?;
        ensure!(found.len() == 1, "Expected one mod");
        let found = found.pop().context("Missing mod")?;
        ensure!(
            found.id == self.entry.id && found.version == self.entry.version,
            "Mod ID or version differs from the index"
        );
        ensure!(!found.has_code, "{CODE}");
        Ok(found)
    }

    /// Final gate inside the import transaction, after unpacking and carrying over the player's settings.
    pub(crate) fn approve(
        &self,
        staged: &Path,
        existing: Option<(&Path, &Manifest)>,
        progress: &Progress,
    ) -> Result<()> {
        let now = existing.map(|(dir, m)| (m.version.to_string(), origin(dir)));
        ensure!(now == self.previous, "Installed copy changed. Review it again before replacing.");
        let doc: toml::Table = fs::read_to_string(staged.join(MANIFEST_FILE))?.parse()?;
        ensure!(!doc.contains_key("library"), "{CODE}");
        if let Some(alternative) = &self.alternative {
            ensure!(existing.is_none(), "This mod was installed while you were browsing. Review it again.");
            alternative.check(staged, &self.entry)?;
        }
        inspect(staged, progress)?;
        let mut marker = File::create_new(staged.join(MARKER)).context("Reserved source file in package")?;
        write!(marker, "https://github.com/{}", self.snapshot.repo.slug)?;
        net::check(progress)
    }

    pub(super) fn run(&self, source: &dyn net::Fetch, progress: &Progress) -> Result<PathBuf> {
        let mut file = tempfile::NamedTempFile::new()?;
        self.download(source, progress, file.as_file_mut())?;
        let found = self.contents(file.path(), progress)?;
        mod_files::add_reviewed(&found, &self.root, progress, Some(self))
    }
}

pub fn install(request: &Install, progress: &Progress) -> Result<PathBuf> {
    ensure!(!request.snapshot.commit.is_empty(), "Example only");
    request.run(&net::Github::new(), progress)
}

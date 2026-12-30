//! A Windows release is flat. Only these files ever enter the game folder.
use crate::i18n::t;
use crate::job::Progress;
use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};
use zip::ZipArchive;

pub const GAME: &str = "nfsmw.exe";
pub const LAUNCHER: &str = "nfsmw-launcher.exe";
pub const MANIFEST: &str = "release.json";
pub const FILES: [&str; 5] = [GAME, "LICENSE-MIT", "LICENSE-APACHE", "NOTICE", LAUNCHER];
pub const LIMIT: u64 = 512 * 1024 * 1024;
const MAX_MANIFEST: u64 = 64 * 1024;

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub version: String,
    pub revision: String,
    files: Vec<Entry>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    size: u64,
    sha256: String,
}

pub fn hex(value: &str, length: usize) -> bool {
    value.len() == length && value.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

pub fn version(value: &str) -> Result<Version> {
    let parsed = Version::parse(value)?;
    ensure!(parsed.pre.is_empty() && parsed.build.is_empty(), "Expected a stable version");
    Ok(parsed)
}

pub fn plain(path: &Path, dir: bool) -> Result<u64> {
    let metadata = path.symlink_metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(metadata.file_attributes() & 0x400 == 0, "Linked paths are not supported");
    }
    ensure!((dir && metadata.is_dir()) || (!dir && metadata.is_file()), "Unexpected file type");
    Ok(metadata.len())
}

pub fn hash(path: &Path) -> Result<String> {
    ensure!(plain(path, false)? <= LIMIT, "File is too large");
    let mut digest = Sha256::new();
    ensure!(
        std::io::copy(&mut File::open(path)?.take(LIMIT + 1), &mut digest)? <= LIMIT,
        "File grew during verification"
    );
    Ok(format!("{:x}", digest.finalize()))
}

impl Manifest {
    pub fn read(dir: &Path) -> Result<Self> {
        let path = dir.join(MANIFEST);
        ensure!(plain(&path, false)? <= MAX_MANIFEST, "Manifest is too large");
        let value: Self = serde_json::from_slice(&fs::read(path)?)?;
        version(&value.version)?;
        ensure!(hex(&value.revision, 40), "Invalid release revision");
        ensure!(value.files.len() == FILES.len(), "Incomplete release");
        let mut total = 0;
        for name in FILES {
            let item = value.files.iter().find(|f| f.name == name).context("Missing release file")?;
            ensure!((1..=LIMIT).contains(&item.size) && hex(&item.sha256, 64), "Invalid file details");
            total += item.size;
        }
        ensure!(total <= 2 * LIMIT, "Release is too large");
        Ok(value)
    }

    pub fn verify(&self, dir: &Path) -> Result<()> {
        for entry in &self.files {
            let path = dir.join(&entry.name);
            ensure!(
                plain(&path, false)? == entry.size && hash(&path)? == entry.sha256,
                t!("update-copy-failed", name = entry.name.as_str())
            );
        }
        Ok(())
    }
}

pub fn unpack(zip: File, stage: &Path, expected: &str, progress: &Progress) -> Result<()> {
    let mut archive = ZipArchive::new(zip)?;
    ensure!(archive.len() == FILES.len() + 1, "Unexpected number of files");
    let mut names = BTreeSet::new();
    let mut total = 0;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let name = file.name()?.to_string();
        ensure!(
            (FILES.contains(&name.as_str()) || name == MANIFEST) && names.insert(name.clone()),
            "Unexpected or duplicate file"
        );
        ensure!(file.is_file() && !file.is_symlink() && !file.encrypted(), "Expected a regular file");
        let max = match name.as_str() {
            MANIFEST => MAX_MANIFEST,
            _ => LIMIT,
        };
        ensure!(file.size() <= max, "Release file is too large");
        total += file.size();
        ensure!(total <= 2 * LIMIT + MAX_MANIFEST, "Release is too large");
        let mut out = File::create_new(stage.join(name))?;
        let size = file.size();
        copy(&mut file, &mut out, size, progress)?;
    }
    let manifest = Manifest::read(stage)?;
    ensure!(manifest.version == expected, "Release version does not match");
    manifest.verify(stage)
}

/// Bound the actual stream independently of the size reported by the server or central directory.
pub fn copy(input: impl Read, out: &mut File, size: u64, progress: &Progress) -> Result<()> {
    let mut input = input.take(size + 1);
    let mut buf = [0; 65536];
    let mut done = 0;
    loop {
        ensure!(!progress.stopped(), t!("update-cancelled"));
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        done += n as u64;
        ensure!(done <= size, "File is longer than expected");
        out.write_all(&buf[..n])?;
        progress.add(n as u64);
    }
    ensure!(done == size, t!("update-interrupted"));
    out.sync_all()?;
    Ok(())
}

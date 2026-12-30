//! Optional graphics runtimes. Only the player's request can write a versioned
//! folder. Release updates, game configuration and mod discovery are independent.
mod download;
#[cfg(test)]
mod tests;
#[cfg(windows)]
mod windows;

use crate::i18n::t;
use crate::{
    job::Progress,
    updater::package::{hash, plain},
};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::LazyLock,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kit {
    Nvidia,
    DirectX,
    Amd,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Adapter {
    #[cfg_attr(not(any(windows, test)), allow(dead_code))]
    Rtx,
    #[cfg_attr(not(any(windows, test)), allow(dead_code))]
    Radeon,
    Other,
    Unknown,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Missing,
    Supplied,
    Installed,
    Damaged,
}

#[derive(Deserialize)]
struct Catalog {
    streamline: Pack,
    dxc: Pack,
    fsr: Pack,
}
#[derive(Deserialize)]
struct Pack {
    version: String,
    /// The files are served one by one, at `url` followed by their path, and not from a ZIP. `sha256` then stands for
    /// the set: it is the hash of its list of file hashes and names.
    #[serde(default)]
    loose: bool,
    url: String,
    size: u64,
    sha256: String,
    files: Vec<Entry>,
}
#[derive(Deserialize)]
struct Entry {
    path: String,
    name: String,
    /// Where the file's packed bytes start in the ZIP, and how long they are.
    #[serde(default)]
    offset: u64,
    #[serde(default)]
    compressed: u64,
    size: u64,
    sha256: String,
}

static PINS: LazyLock<Catalog> =
    LazyLock::new(|| serde_json::from_str(include_str!("vendor/pins.json")).expect("checked release pins"));
const OWNER: &str = ".installed";
const ROOT: &str = ".nfsmw-graphics";

#[cfg(any(windows, test))]
fn is_rtx(vendor: u32, name: &str) -> bool {
    vendor == 0x10de && name.split_whitespace().any(|word| word.eq_ignore_ascii_case("RTX"))
}

/// The card a game would run on, of vendor, name and own memory each: an RTX card if there is one, else the one with the
/// most memory. A Ryzen brings a small Radeon of its own, which says nothing about the card beside it.
#[cfg(any(windows, test))]
fn kind(cards: &[(u32, String, usize)]) -> Adapter {
    if cards.iter().any(|(vendor, name, _)| is_rtx(*vendor, name)) {
        return Adapter::Rtx;
    }
    match cards.iter().max_by_key(|card| card.2) {
        Some((0x1002, ..)) => Adapter::Radeon,
        Some(_) => Adapter::Other,
        None => Adapter::Unknown,
    }
}

pub fn detect() -> Adapter {
    #[cfg(windows)]
    {
        windows::detect()
    }
    #[cfg(not(windows))]
    {
        Adapter::Other
    }
}

impl Kit {
    fn pack(self) -> &'static Pack {
        match self {
            Self::Nvidia => &PINS.streamline,
            Self::DirectX => &PINS.dxc,
            Self::Amd => &PINS.fsr,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Nvidia => "NVIDIA DLSS and NVIDIA Reflex",
            Self::DirectX => "Direct3D 12 files",
            Self::Amd => "AMD FSR 4",
        }
    }
    pub fn vendor(self) -> &'static str {
        match self {
            Self::Nvidia => "NVIDIA",
            Self::DirectX => "Microsoft",
            Self::Amd => "AMD",
        }
    }
    pub fn page(self) -> &'static str {
        match self {
            Self::Nvidia => "https://github.com/NVIDIA-RTX/Streamline/releases/tag/v2.14.16",
            Self::DirectX => "https://github.com/microsoft/DirectXShaderCompiler/releases/tag/v1.10.2611",
            Self::Amd => "https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/releases/tag/v2.4.0",
        }
    }
    /// The bytes a download of this set moves.
    pub fn bytes(self) -> u64 {
        let pack = self.pack();
        pack.files.iter().map(|f| if pack.loose { f.size } else { f.compressed }).sum()
    }
    /// The sets one button fetches. FSR 4 runs under Direct3D 12, which needs Microsoft's compiler as well.
    pub fn with_needed(self, directx: State) -> Vec<Self> {
        match self {
            Self::Amd if directx == State::Missing => vec![Self::DirectX, self],
            _ => vec![self],
        }
    }
    fn directory(self, root: &Path) -> PathBuf {
        let id = match self {
            Self::Nvidia => "streamline",
            Self::DirectX => "dxc",
            Self::Amd => "fsr",
        };
        root.join(ROOT).join(format!("{id}-{}", self.pack().version))
    }
    pub fn state(self, root: &Path) -> State {
        if self.pack().files.iter().filter(|e| e.name.ends_with(".dll")).all(|e| root.join(&e.name).is_file()) {
            return State::Supplied;
        }
        let dir = self.directory(root);
        if !dir.exists() {
            return State::Missing;
        }
        if self.owned(root).is_err() || !self.pack().files.iter().all(|e| e.valid(&dir)) {
            return State::Damaged;
        }
        State::Installed
    }
    fn owned(self, root: &Path) -> Result<PathBuf> {
        let dir = self.directory(root);
        plain(&root.join(ROOT), true)?;
        plain(&dir, true)?;
        let marker = dir.join(OWNER);
        ensure!(
            plain(&marker, false)? == 64 && fs::read_to_string(marker)? == self.pack().sha256,
            "Unrecognised folder."
        );
        for entry in dir.read_dir()? {
            let path = entry?.path();
            plain(&path, false)?;
            let name = path.file_name().unwrap_or_default();
            ensure!(
                name == OWNER || self.pack().files.iter().any(|f| name == f.name.as_str()),
                t!("graphics-unexpected-files")
            );
        }
        Ok(dir)
    }
    pub fn offered(self, state: State, adapter: Adapter, setup: bool) -> bool {
        if state == State::Supplied || !cfg!(windows) {
            return false;
        }
        match self {
            Self::DirectX => !setup,
            Self::Nvidia if setup => adapter == Adapter::Rtx && state == State::Missing,
            Self::Nvidia => !matches!(adapter, Adapter::Other | Adapter::Radeon) || state != State::Missing,
            Self::Amd if setup => adapter == Adapter::Radeon && state == State::Missing,
            Self::Amd => adapter == Adapter::Radeon || state != State::Missing,
        }
    }
    pub fn remove(self, root: &Path) -> Result<()> {
        let dir = self.owned(root)?;
        // Isolate the set before removing files. Never follow links or remove a
        // directory provided by the player, even if a DLL has the expected name.
        let temp = tempfile::tempdir_in(root.join(ROOT))?;
        fs::rename(dir, temp.path().join("removed"))?;
        temp.close()?;
        Ok(())
    }
    pub fn terms(self, progress: &Progress) -> Result<String> {
        download::terms(self.pack(), progress)
    }
    pub fn install(self, root: &Path, progress: &Progress) -> Result<()> {
        ensure!(self.state(root) == State::Missing, t!("graphics-files-present"));
        let parent = root.join(ROOT);
        if !parent.exists() {
            fs::create_dir(&parent)?
        }
        plain(&parent, true)?;
        let stage = tempfile::tempdir_in(&parent)?;
        let pack = self.pack();
        download::fetch(pack, stage.path(), progress)?;
        progress.set_total(0);
        for entry in &pack.files {
            ensure!(!progress.stopped(), "Cancelled");
            if entry.name.ends_with(".dll") {
                #[cfg(windows)]
                windows::signature(self, &stage.path().join(&entry.name))?;
                #[cfg(not(windows))]
                anyhow::bail!("Requires Windows.");
            }
        }
        ensure!(!progress.stopped(), "Cancelled");
        fs::write(stage.path().join(OWNER), &pack.sha256)?;
        fs::rename(stage.path(), self.directory(root))?;
        Ok(())
    }
}

impl Entry {
    fn valid(&self, dir: &Path) -> bool {
        let file = dir.join(&self.name);
        plain(&file, false).is_ok_and(|n| n == self.size) && hash(&file).is_ok_and(|s| s == self.sha256)
    }
}

/// Apply only to the game process. A prior SDK version or damaged file never
/// enters the search path. The game still has its ordinary fallback.
pub fn configure(command: &mut Command, root: &Path) {
    if !cfg!(windows) {
        return;
    }
    let mut paths = Vec::new();
    for kit in [Kit::Nvidia, Kit::DirectX, Kit::Amd] {
        if kit.state(root) != State::Installed {
            continue;
        }
        let dir = kit.directory(root);
        match kit {
            Kit::Nvidia => command.env("STREAMLINE_PLUGIN_DIR", &dir),
            Kit::Amd => command.env("FIDELITYFX_PLUGIN_DIR", &dir),
            Kit::DirectX => command,
        };
        paths.push(dir);
    }
    if paths.is_empty() {
        return;
    }
    if let Some(path) = std::env::var_os("PATH") {
        paths.extend(std::env::split_paths(&path));
    }
    if let Ok(path) = std::env::join_paths(paths) {
        command.env("PATH", path);
    }
}

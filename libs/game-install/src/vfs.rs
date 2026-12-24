//! Case-insensitive access to the install, with optional overlay layers above it.
//!
//! Windows games address files case-insensitively, and shipped names often mix
//! cases (`GlobalB.lzc`, `GLOBALA.BUN`). On Linux the filesystem is
//! case-sensitive, so we index the whole tree once and resolve every lookup
//! through a lower-cased key.
//!
//! Layers: the install is the lowest layer. Each overlay (see
//! [`GameDir::add_overlay`]) is a directory whose files replace or add to the
//! files below it. The highest priority wins; at equal priority the overlay
//! added later wins. Overlays work on whole files only.
//!
//! A layer's file may be **lazy** ([`LazySource`]): a small stub the layer's owner replaces with the real bytes when the
//! file is read.

mod lazy;
mod overlay;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};

use lazy::LazySources;
pub use lazy::{LazySource, MAX_STUB_BYTES, stub as lazy_stub};
use overlay::Overlay;
pub use overlay::{LayerError, LayerInfo, Provider};

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("{0} is not a directory")]
    NotADirectory(PathBuf),
    #[error("could not index {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
}

/// Lower-cased relative path with `/` separators -> real path, for one layer.
type FileMap = HashMap<String, PathBuf>;

/// An indexed, read-only view of the install directory and the overlays above it.
#[derive(Debug, Clone)]
pub struct GameDir {
    root: PathBuf,
    /// The install, the lowest layer. Shared by clones: the index is built once and never changes, and a clone
    /// of the directory (the game keeps many) is a reference count, not a copy of every path.
    files: Arc<FileMap>,
    /// Overlays in ascending priority. Equal priorities keep the order they were
    /// added in, so the last entry is the highest layer and is searched first.
    overlays: Vec<Overlay>,
    /// Overlays added after start-up (`add_late_overlay`), shared by every clone, so a layer that appears while the
    /// game runs is seen by the copies the scenes already hold.
    late: Arc<LateLayers>,
    /// The makers of lazy files, by the owner a stub names. Shared by every clone, like the late layers.
    lazy: Arc<LazySources>,
}

/// The layers added while the game runs. Each is leaked on purpose: an entry lives for the rest of the run, which lets
/// a lookup hand out a path from it without holding the lock. A run adds a handful, one per mod that generates content.
#[derive(Debug, Default)]
struct LateLayers {
    layers: RwLock<Vec<&'static Overlay>>,
}

/// Normalise a game-relative path: `/` or `\` separators, `.` and empty segments dropped,
/// lower case. A leading `/` is read as "from the root". Returns `None` for a path that
/// would leave its root: a `..` segment, or a segment with a colon (a drive prefix such as `C:`).
fn key(rel: &str) -> Option<String> {
    let mut parts = Vec::new();
    for part in rel.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => return None,
            _ if part.contains(':') => return None,
            _ => parts.push(part.to_ascii_lowercase()),
        }
    }
    Some(parts.join("/"))
}

/// The key prefix of the entries directly inside `rel`: empty for the root, else `dir/`.
fn child_prefix(rel: &str) -> Option<String> {
    let k = key(rel)?;
    if k.is_empty() {
        return Some(k);
    }
    Some(format!("{k}/"))
}

/// The original spelling of a directory. `real` is a file inside it and `tail` is the
/// part of the path below the directory.
fn dir_name(real: &Path, tail: &str) -> Option<String> {
    let depth = tail.matches('/').count() + 1;
    let mut dir = real;
    for _ in 0..depth {
        dir = dir.parent()?;
    }
    Some(dir.file_name()?.to_string_lossy().into_owned())
}

impl GameDir {
    /// Index every file under `root`.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, OpenError> {
        let root = root.into();
        if !root.is_dir() {
            return Err(OpenError::NotADirectory(root));
        }
        let mut files = HashMap::new();
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            let entries = std::fs::read_dir(&dir).map_err(|source| OpenError::Io { path: dir.clone(), source })?;
            for entry in entries {
                let entry = entry.map_err(|source| OpenError::Io { path: dir.clone(), source })?;
                let path = entry.path();
                let ty = entry.file_type().map_err(|source| OpenError::Io { path: path.clone(), source })?;
                if ty.is_dir() {
                    stack.push(path);
                    continue;
                }
                let Ok(rel) = path.strip_prefix(&root) else { continue };
                let Some(k) = key(&rel.to_string_lossy()) else { continue };
                files.insert(k, path);
            }
        }
        log::debug!("indexed {} files under {}", files.len(), root.display());
        Ok(Self { root, files: Arc::new(files), overlays: Vec::new(), late: Arc::default(), lazy: Arc::default() })
    }

    /// Add a layer above the ones already there. Its files replace or add to the files
    /// below. Symlinks are followed only when they resolve to a file inside `root`.
    pub fn add_overlay(&mut self, id: &str, root: impl AsRef<Path>, priority: i32) -> Result<(), LayerError> {
        if self.has_layer(id) {
            return Err(LayerError::DuplicateId(id.to_owned()));
        }
        let overlay = Overlay::index(id, root.as_ref(), priority)?;
        self.overlays.push(overlay);
        // Stable sort: layers of equal priority keep the order they were added in.
        self.overlays.sort_by_key(|o| o.priority);
        Ok(())
    }

    /// Add a layer while the game runs. Unlike [`add_overlay`](Self::add_overlay) it works through a shared reference
    /// and reaches every clone of this directory, including the ones scenes already hold, so a mod that produces files
    /// after start-up can still serve them. The layer is kept for the rest of the run. At equal priority a late layer
    /// wins over one added at start-up.
    pub fn add_late_overlay(&self, id: &str, root: impl AsRef<Path>, priority: i32) -> Result<(), LayerError> {
        let overlay: &'static Overlay = Box::leak(Box::new(Overlay::index(id, root.as_ref(), priority)?));
        let mut late = self.late.layers.write().unwrap_or_else(PoisonError::into_inner);
        if self.overlays.iter().any(|o| o.id == id) || late.iter().any(|o| o.id == id) {
            return Err(LayerError::DuplicateId(id.to_owned()));
        }
        late.push(overlay);
        late.sort_by_key(|o| o.priority);
        Ok(())
    }

    /// Whether a layer with this id is there, added at start-up or later.
    pub fn has_layer(&self, id: &str) -> bool {
        let late = self.late.layers.read().unwrap_or_else(PoisonError::into_inner);
        self.overlays.iter().any(|o| o.id == id) || late.iter().any(|o| o.id == id)
    }

    /// The files the layer `id` serves, as lower-case paths in no order. None for a layer that is not there.
    pub fn layer_files(&self, id: &str) -> Vec<String> {
        let layer = self.overlays_top_down().into_iter().find(|o| o.id == id);
        layer.map(|o| o.files.keys().cloned().collect()).unwrap_or_default()
    }

    /// Whether the install itself has the file, whatever the layers above it serve.
    pub fn in_install(&self, rel: &str) -> bool {
        key(rel).is_some_and(|k| self.files.contains_key(&k))
    }

    /// Every overlay, highest first: by priority, and at equal priority the one added last (late layers after the
    /// start-up ones).
    fn overlays_top_down(&self) -> Vec<&Overlay> {
        let late = self.late.layers.read().unwrap_or_else(PoisonError::into_inner);
        let mut all: Vec<(usize, &Overlay)> = self.overlays.iter().chain(late.iter().copied()).enumerate().collect();
        all.sort_by_key(|(order, o)| std::cmp::Reverse((o.priority, *order)));
        all.into_iter().map(|(_, o)| o).collect()
    }

    /// The install root (overlays are not under it).
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Number of distinct files visible through all layers.
    pub fn file_count(&self) -> usize {
        self.layers_top_down().into_iter().flat_map(|files| files.keys()).collect::<HashSet<_>>().len()
    }

    /// The layers from the highest to the lowest: the overlays first, then the install.
    pub fn layers(&self) -> Vec<LayerInfo<'_>> {
        let mut out: Vec<LayerInfo<'_>> = self
            .overlays_top_down()
            .into_iter()
            .map(|o| LayerInfo {
                provider: Provider::Overlay(o.id.as_str()),
                priority: Some(o.priority),
                root: o.root.as_path(),
                file_count: o.files.len(),
            })
            .collect();
        out.push(LayerInfo {
            provider: Provider::Install,
            priority: None,
            root: &self.root,
            file_count: self.files.len(),
        });
        out
    }

    /// The real path of a game-relative file, matched case-insensitively. Overlays win over the install.
    pub fn resolve(&self, rel: &str) -> Option<&Path> {
        let k = key(rel)?;
        self.winner(&k).map(|(_, real)| real.as_path())
    }

    /// Which layer serves a game-relative file, for logs and the mod manager.
    pub fn provider(&self, rel: &str) -> Option<Provider<'_>> {
        let k = key(rel)?;
        self.winner(&k).map(|(provider, _)| provider)
    }

    pub fn exists(&self, rel: &str) -> bool {
        self.resolve(rel).is_some()
    }

    /// Size in bytes of the file that a lookup finds.
    pub fn size(&self, rel: &str) -> io::Result<u64> {
        Ok(std::fs::metadata(self.require(rel)?)?.len())
    }

    /// Read a whole file. A lazy file (a stub of a layer, [`lazy_stub`]) is read from the source added for its owner.
    pub fn read(&self, rel: &str) -> io::Result<Vec<u8>> {
        let bytes = std::fs::read(self.require(rel)?)?;
        let stub = lazy::parse(&bytes).map(|(owner, key)| (owner.to_owned(), key.to_owned()));
        let Some((owner, key)) = stub else { return Ok(bytes) };
        self.lazy.read(&owner, &key)
    }

    /// Say who makes the lazy files whose stubs name `owner`: `source` is asked for the bytes each time one is read, from
    /// whatever thread reads it. It works through a shared reference and reaches every clone of this directory. A second
    /// source for the same owner replaces the first.
    pub fn add_lazy_source(&self, owner: &str, source: Arc<dyn LazySource>) {
        self.lazy.add(owner, source);
    }

    /// Open a file for reading (e.g. to read many ranges of a large stream file).
    pub fn open_file(&self, rel: &str) -> io::Result<std::fs::File> {
        std::fs::File::open(self.require(rel)?)
    }

    /// Read `len` bytes at `offset` of a file.
    pub fn read_range(&self, rel: &str, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        use std::io::{Read, Seek, SeekFrom};
        let mut file = self.open_file(rel)?;
        file.seek(SeekFrom::Start(offset))?;
        let mut buf = vec![0; len];
        file.read_exact(&mut buf)?;
        Ok(buf)
    }

    fn require(&self, rel: &str) -> io::Result<&Path> {
        self.resolve(rel).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("{rel} is not in the install")))
    }

    /// Names (original case) of the files directly in `rel`, sorted. On a name clash the
    /// highest layer's spelling is used.
    pub fn files_in(&self, rel: &str) -> Vec<String> {
        let Some(prefix) = child_prefix(rel) else { return Vec::new() };
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for files in self.layers_top_down() {
            for (k, real) in files {
                let Some(rest) = k.strip_prefix(prefix.as_str()) else { continue };
                if rest.contains('/') {
                    continue;
                }
                if !seen.insert(k.as_str()) {
                    continue;
                }
                let Some(name) = real.file_name() else { continue };
                out.push(name.to_string_lossy().into_owned());
            }
        }
        out.sort_unstable_by_key(|s| s.to_ascii_lowercase());
        out
    }

    /// Names (original case) of the immediate subdirectories of `rel`, sorted. On a name
    /// clash the highest layer's spelling is used.
    pub fn subdirectories(&self, rel: &str) -> Vec<String> {
        let Some(prefix) = child_prefix(rel) else { return Vec::new() };
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for files in self.layers_top_down() {
            for (k, real) in files {
                let Some(rest) = k.strip_prefix(prefix.as_str()) else { continue };
                let Some((dir_key, tail)) = rest.split_once('/') else { continue };
                if !seen.insert(dir_key) {
                    continue;
                }
                let Some(name) = dir_name(real, tail) else { continue };
                out.push(name);
            }
        }
        out.sort_unstable_by_key(|s| s.to_ascii_lowercase());
        out
    }

    /// The overlays from the highest to the lowest, then the install.
    fn layers_top_down(&self) -> Vec<&FileMap> {
        let mut layers: Vec<&FileMap> = self.overlays_top_down().into_iter().map(|o| &*o.files).collect();
        layers.push(&self.files);
        layers
    }

    /// The layer and real path of the highest file under a normalised key.
    fn winner(&self, k: &str) -> Option<(Provider<'_>, &PathBuf)> {
        let own = self.overlays.iter().rev().find_map(|o| o.files.get(k).map(|real| (o, real)));
        let late = {
            let late = self.late.layers.read().unwrap_or_else(PoisonError::into_inner);
            late.iter().rev().find_map(|&o| o.files.get(k).map(|real| (o, real)))
        };
        let best = match (own, late) {
            (Some(own), Some(late)) if late.0.priority >= own.0.priority => Some(late),
            (Some(own), _) => Some(own),
            (None, late) => late,
        };
        if let Some((overlay, real)) = best {
            return Some((Provider::Overlay(overlay.id.as_str()), real));
        }
        self.files.get(k).map(|real| (Provider::Install, real))
    }
}

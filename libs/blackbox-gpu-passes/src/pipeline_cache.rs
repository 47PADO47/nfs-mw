//! The Vulkan pipeline cache: the driver's compiled pipelines, kept in a file so the next start compiles fewer of
//! them. Every renderer built on these passes uses this code, so the file, its name and the way it is written are the
//! same whichever renderer made it. The other APIs have no such cache and get none.
//!
//! The file lives in the directory the caller names, under the key `wgpu::util::pipeline_cache_key` gives for the
//! adapter. It is derived data: delete it at any time.
//!
//! A driver never takes a pipeline out of its cache, so the pipelines of older builds pile up in the file. One that has
//! grown past [`LARGEST_FILE`] is left alone at the next start, and the save of that run replaces it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The largest file a cache starts from, in bytes. The pipelines of one build take 20 to 30 MB with everything on, so
/// this keeps those of a few builds and settings.
const LARGEST_FILE: u64 = 128 << 20;

/// How often a long build is saved while it runs.
const SAVE_EVERY: Duration = Duration::from_secs(15);

/// The cache in use, so that a program that ends in the middle of a long build keeps what was built.
struct Open {
    cache: wgpu::PipelineCache,
    path: PathBuf,
    /// When it was opened or last saved during a build.
    saved: Instant,
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);

fn open_cache() -> MutexGuard<'static, Option<Open>> {
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The file the cache for `info` lives in, under `dir`. `None` when the adapter has no cache key (only Vulkan has one).
pub fn file_for(dir: &Path, info: &wgpu::AdapterInfo) -> Option<PathBuf> {
    Some(dir.join(wgpu::util::pipeline_cache_key(info)?))
}

/// The cache for `device` and the file it is saved to. The cache starts from that file's data when there is one.
/// `None` when there is no `dir`, the adapter has no cache key or the device did not get `Features::PIPELINE_CACHE`.
pub fn open(
    device: &wgpu::Device,
    info: &wgpu::AdapterInfo,
    dir: Option<&Path>,
) -> Option<(wgpu::PipelineCache, PathBuf)> {
    let path = file_for(dir?, info)?;
    if !device.features().contains(wgpu::Features::PIPELINE_CACHE) {
        return None;
    }
    let data = read_up_to(&path, LARGEST_FILE);
    let cache = create(device, data.as_deref());
    *open_cache() = Some(Open { cache: cache.clone(), path: path.clone(), saved: Instant::now() });
    Some((cache, path))
}

/// Saves the cache in use now, on the calling thread. For a program that is about to end without its renderer.
pub fn save_open() {
    let open = open_cache().as_ref().map(|open| (open.cache.clone(), open.path.clone()));
    if let Some((cache, path)) = open {
        save(&cache, &path);
    }
}

/// The renderer that opened the cache of `path` is going: nothing keeps its device alive after this.
pub fn close(path: &Path) {
    let mut open = open_cache();
    if open.as_ref().is_some_and(|open| open.path == path) {
        *open = None;
    }
}

/// A pipeline was made. During a long build the cache is saved now and then, so a program that is ended halfway does not
/// begin again from nothing.
pub(crate) fn made_one() {
    let Ok(mut open) = OPEN.try_lock() else { return };
    let Some(open) = open.as_mut().filter(|open| open.saved.elapsed() >= SAVE_EVERY) else { return };
    open.saved = Instant::now();
    save_in_background(&open.cache, &open.path);
}

/// The data in `path`, unless there is more than `largest` bytes of it. A file that cannot be read starts the cache
/// empty, like one that is not there.
fn read_up_to(path: &Path, largest: u64) -> Option<Vec<u8>> {
    let size = std::fs::metadata(path).ok()?.len();
    if size > largest {
        log::info!("the pipeline cache {} has grown to {size} bytes: starting a new one", path.display());
        return None;
    }
    std::fs::read(path).ok()
}

/// The cache for `device`, filled from `data` (what an earlier run saved), or empty without data.
#[allow(unsafe_code)]
fn create(device: &wgpu::Device, data: Option<&[u8]>) -> wgpu::PipelineCache {
    // SAFETY: `data` is only ever bytes a renderer saved with `PipelineCache::get_data` into the file `file_for` names,
    // in the per-user directory the caller gave (never shipped); nothing else is read here. `fallback: true` makes the
    // driver check the header (vendor, device and driver UUID) and start empty on a mismatch or corruption, so a stale
    // or damaged file costs only the compile time it would have saved.
    unsafe {
        device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
            label: Some("blackbox pipelines"),
            data,
            fallback: true,
        })
    }
}

/// Write the cache's data to `path`. A cache without data (not Vulkan) writes nothing. Failures are logged, not
/// returned: a missing cache only costs compile time.
pub fn save(cache: &wgpu::PipelineCache, path: &Path) {
    let Some(data) = cache.get_data() else { return };
    write_logged(path, &data);
}

/// Like [`save`], on a thread of its own: copying a cache out of the driver takes about a tenth of a second for a large
/// one, and the frame waits for neither that nor the disk. Wait for the returned thread before the device goes and
/// before saving again. `None` when the thread did not start.
pub fn save_in_background(cache: &wgpu::PipelineCache, path: &Path) -> Option<JoinHandle<()>> {
    let (cache, path) = (cache.clone(), path.to_owned());
    std::thread::Builder::new()
        .name("pipeline cache save".to_owned())
        .spawn(move || save(&cache, &path))
        .inspect_err(|e| log::warn!("could not start the pipeline cache save: {e}"))
        .ok()
}

fn write_logged(path: &Path, data: &[u8]) {
    if holds(path, data) {
        return;
    }
    match write_atomic(path, data) {
        Ok(()) => log::debug!("saved the pipeline cache to {} ({} bytes)", path.display(), data.len()),
        Err(e) => log::warn!("could not save the pipeline cache to {}: {e}", path.display()),
    }
}

/// Whether `path` holds exactly `data`: nothing was compiled since it was written.
fn holds(path: &Path, data: &[u8]) -> bool {
    std::fs::metadata(path).is_ok_and(|file| file.len() == data.len() as u64)
        && std::fs::read(path).is_ok_and(|saved| saved == data)
}

/// Write `data` to `path` through a `.tmp` file renamed over it, so a crash mid-write keeps the previous file. The
/// temporary file is named per write, so two saves running at once do not share one.
fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    static WRITES: AtomicU32 = AtomicU32::new(0);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut temp = path.as_os_str().to_owned();
    temp.push(format!(".{}.tmp", WRITES.fetch_add(1, Ordering::Relaxed)));
    let temp = PathBuf::from(temp);
    std::fs::write(&temp, data)?;
    std::fs::rename(&temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(backend: wgpu::Backend) -> wgpu::AdapterInfo {
        wgpu::AdapterInfo {
            name: "test adapter".to_owned(),
            vendor: 0x10de,
            device: 0x2684,
            device_type: wgpu::DeviceType::DiscreteGpu,
            device_pci_bus_id: String::new(),
            driver: String::new(),
            driver_info: String::new(),
            backend,
            subgroup_min_size: 0,
            subgroup_max_size: 0,
            transient_saves_memory: None,
            limit_bucket: None,
        }
    }

    #[test]
    fn a_vulkan_adapter_saves_to_a_file_named_after_its_vendor_and_device() {
        let dir = Path::new("cache").join("pipelines");
        let path = file_for(&dir, &info(wgpu::Backend::Vulkan)).expect("Vulkan has a cache key");
        // 0x10de and 0x2684 in decimal.
        assert_eq!(path, dir.join("wgpu_pipeline_cache_vulkan_4318_9860"));
    }

    #[test]
    fn an_adapter_without_a_cache_key_has_no_file() {
        assert_eq!(file_for(Path::new("cache"), &info(wgpu::Backend::Dx12)), None);
        assert_eq!(file_for(Path::new("cache"), &info(wgpu::Backend::Gl)), None);
    }

    /// An empty directory of its own for the test `name`.
    fn empty_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("blackbox-gpu-passes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a directory for the test");
        dir
    }

    #[test]
    fn a_file_that_has_grown_too_large_or_is_missing_starts_the_cache_empty() {
        let dir = empty_dir("large-cache");
        let path = dir.join("cache");
        assert_eq!(read_up_to(&path, 4), None, "no file");
        std::fs::write(&path, b"four").expect("a file");
        assert_eq!(read_up_to(&path, 4).as_deref(), Some(b"four".as_slice()));
        assert_eq!(read_up_to(&path, 3), None, "too large");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_is_only_written_when_its_data_changed() {
        let dir = empty_dir("unchanged-cache");
        let path = dir.join("cache");
        assert!(!holds(&path, b"data"), "no file");
        write_logged(&path, b"data");
        assert!(holds(&path, b"data"));
        assert!(!holds(&path, b"date"), "a damaged file of the same size is written again");
        write_logged(&path, b"date");
        assert!(holds(&path, b"date"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn writing_replaces_the_file_and_leaves_no_temporary_one() {
        let dir = std::env::temp_dir().join(format!("blackbox-gpu-passes-pipeline-cache-{}", std::process::id()));
        let path = dir.join("cache");
        write_atomic(&path, b"first").expect("a first write");
        write_atomic(&path, b"second").expect("a second write");
        assert_eq!(std::fs::read(&path).expect("read back"), b"second".to_vec());
        let leftovers = std::fs::read_dir(&dir).expect("list the directory").count();
        assert_eq!(leftovers, 1, "only the cache file is left");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

//! Background loading of sections: a few worker threads read and parse
//! sections on request; the caller polls for results each frame.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};

use blackbox_streaming::StreamingSection;

use super::carbon::CarbonSections;
use super::coarse::{self, MayCoarsen};
use super::{SectionData, load_section, parse_section};

pub enum StreamerEvent {
    Loaded(Box<SectionData>),
    Failed { index: usize, error: String },
    Collision { index: usize, result: Result<Vec<blackbox_collision::CollisionPack>, String> },
}

enum Request {
    Full(usize),
    Collision(usize),
}

impl Request {
    /// The answer to a request that could not be met.
    fn failed(&self, error: &str) -> StreamerEvent {
        match *self {
            Request::Full(index) => StreamerEvent::Failed { index, error: error.to_owned() },
            Request::Collision(index) => StreamerEvent::Collision { index, result: Err(error.to_owned()) },
        }
    }
}

/// Work a worker does on a section it has parsed, beyond reading it: whatever the caller can compute without a
/// renderer (it stores the result in [`SectionData::prepared`]). Installed once ([`Streamer::set_prepare`]).
pub type Prepare = dyn Fn(&mut SectionData) + Send + Sync;

/// Makes the bytes of section `index` of a streamer that has no stream file: a whole section file, as the install's
/// sections are, for a world whose pieces are made when they are asked for (`docs/specs/second-world.md`). Called on the
/// loader threads, several at once.
pub type SectionReader = dyn Fn(usize) -> Result<Vec<u8>, String> + Send + Sync;

/// Where the workers get a section's bytes.
enum Source {
    /// A stream file, opened once by each worker, the section read at its offset. The sections of a joined city are read
    /// from its own files.
    File(PathBuf, Option<Arc<CarbonSections>>),
    /// A function that makes the whole section.
    Made(Arc<SectionReader>),
}

/// What the caller tells the workers while they run: stop, drop these requests, rewrite and prepare sections like this.
struct Control {
    stop: AtomicBool,
    /// Per section index: the caller no longer wants the request that is still queued. [`Streamer::request`] clears it.
    cancelled: Vec<AtomicBool>,
    prepare: OnceLock<Box<Prepare>>,
    rewrite: OnceLock<Box<Prepare>>,
    may_coarsen: OnceLock<Box<MayCoarsen>>,
}

impl Control {
    fn new(sections: usize) -> Self {
        Self {
            stop: AtomicBool::new(false),
            cancelled: (0..sections).map(|_| AtomicBool::new(false)).collect(),
            prepare: OnceLock::new(),
            rewrite: OnceLock::new(),
            may_coarsen: OnceLock::new(),
        }
    }

    fn set_cancelled(&self, index: usize, cancelled: bool) {
        let Some(flag) = self.cancelled.get(index) else { return };
        flag.store(cancelled, Ordering::Relaxed);
    }

    /// Whether a worker that took `request` off the queue should drop it unread.
    fn skips(&self, request: &Request) -> bool {
        match request {
            Request::Full(index) => self.cancelled.get(*index).is_some_and(|flag| flag.load(Ordering::Relaxed)),
            Request::Collision(_) => false,
        }
    }
}

pub struct Streamer {
    requests: Option<Sender<Request>>,
    results: Receiver<StreamerEvent>,
    workers: Vec<std::thread::JoinHandle<()>>,
    /// Whether the renderer draws block-compressed textures; read by the workers for each section they load.
    bc_supported: Arc<AtomicBool>,
    control: Arc<Control>,
}

impl Streamer {
    /// Start `threads` workers reading from `stream_path`. Until [`Streamer::set_bc_supported`] says otherwise,
    /// the workers assume block-compressed textures can be drawn as they are.
    pub fn spawn(stream_path: PathBuf, sections: Vec<StreamingSection>, threads: usize) -> Self {
        Self::spawn_joined(stream_path, None, sections, threads)
    }

    /// [`Streamer::spawn`] for a world with Carbon's city in it: `joined` reads the sections it holds.
    pub fn spawn_joined(
        stream_path: PathBuf,
        joined: Option<Arc<CarbonSections>>,
        sections: Vec<StreamingSection>,
        threads: usize,
    ) -> Self {
        Self::spawn_from(Source::File(stream_path, joined), sections, threads)
    }

    /// Start `threads` workers that get each section's bytes from `reader` instead of a stream file: `reader(index)` is the
    /// whole section file of `sections[index]`.
    pub fn spawn_made(reader: Arc<SectionReader>, sections: Vec<StreamingSection>, threads: usize) -> Self {
        Self::spawn_from(Source::Made(reader), sections, threads)
    }

    fn spawn_from(source: Source, sections: Vec<StreamingSection>, threads: usize) -> Self {
        let source = Arc::new(source);
        let (req_tx, req_rx) = channel::<Request>();
        let (res_tx, res_rx) = channel();
        let req_rx = Arc::new(Mutex::new(req_rx));
        let control = Arc::new(Control::new(sections.len()));
        let sections = Arc::new(sections);
        let bc_supported = Arc::new(AtomicBool::new(true));
        let workers = (0..threads.max(1))
            .map(|n| {
                let (req_rx, res_tx, sections, source, bc, control) = (
                    req_rx.clone(),
                    res_tx.clone(),
                    sections.clone(),
                    source.clone(),
                    bc_supported.clone(),
                    control.clone(),
                );
                std::thread::Builder::new()
                    .name(format!("section-loader-{n}"))
                    .spawn(move || worker(&source, &sections, &req_rx, &res_tx, &bc, &control))
                    .expect("spawning a section loader thread")
            })
            .collect();
        Self { requests: Some(req_tx), results: res_rx, workers, bc_supported, control }
    }

    /// Tell the workers whether the renderer draws block-compressed textures. Sections loaded after this decode the
    /// textures the renderer needs decoded (`SectionData::decode_for_upload`); the render thread checks the same rule.
    pub fn set_bc_supported(&self, supported: bool) {
        self.bc_supported.store(supported, Ordering::Relaxed);
    }

    /// Have the workers run `prepare` on every section they load from now on, after the textures are decoded. Only the
    /// first call counts. Sections loaded before it arrive unprepared, so the receiver must cope with both.
    pub fn set_prepare(&self, prepare: Box<Prepare>) {
        let _ = self.control.prepare.set(prepare);
    }

    /// Have the workers run `rewrite` on every section they load from now on, right after it is parsed and before its
    /// textures are decoded: it may change the section's solids (a mod's replacement models, `docs/modding/effect-variants.md`;
    /// their textures are not added here, the residency uploads them once). It runs for every section, so it decides itself
    /// whether it has anything to do.
    /// Only the first call counts.
    pub fn set_rewrite(&self, rewrite: Box<Prepare>) {
        let _ = self.control.rewrite.set(rewrite);
    }

    /// Have the workers read the shared sets from now on without the finest levels of the big textures `may` accepts
    /// ([`SectionData::finer`]). Only the first call counts.
    pub fn set_coarse(&self, may: Box<MayCoarsen>) {
        let _ = self.control.may_coarsen.set(may);
    }

    pub fn request(&self, index: usize) {
        let Some(tx) = &self.requests else { return };
        self.control.set_cancelled(index, false);
        let _ = tx.send(Request::Full(index));
    }

    /// Drop the queued request for section `index` if no worker has started it. A section already being read still
    /// arrives, and the receiver ignores it. A later [`Streamer::request`] for the same index is not affected.
    pub fn cancel(&self, index: usize) {
        self.control.set_cancelled(index, true);
    }

    pub fn request_collision(&self, index: usize) {
        if let Some(tx) = &self.requests {
            let _ = tx.send(Request::Collision(index));
        }
    }

    /// A finished section, if any.
    pub fn poll(&self) -> Option<StreamerEvent> {
        self.results.try_recv().ok()
    }
}

impl Drop for Streamer {
    fn drop(&mut self) {
        // Workers leave after the section they are on: the queued requests are not worked off.
        self.control.stop.store(true, Ordering::Relaxed);
        self.requests = None;
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
    }
}

/// What a worker reads a section from: its own handle of the stream file, or the function that makes the section.
enum Reader<'a> {
    File(std::fs::File, Arc<Path>, Option<&'a CarbonSections>),
    Made(&'a SectionReader),
}

impl Reader<'_> {
    /// The whole section `index`, parsed.
    fn load(
        &mut self,
        index: usize,
        section: &StreamingSection,
        may_coarsen: Option<&MayCoarsen>,
    ) -> anyhow::Result<SectionData> {
        match self {
            Reader::File(_, _, Some(joined)) if joined.holds(index) => joined.load(index),
            Reader::File(file, path, joined) => {
                let coarse = match may_coarsen.filter(|_| !section.is_spatial()) {
                    Some(may) => {
                        let may = |name: &str, hash| may(name, hash) && !crate::texture_packs::names(hash);
                        coarse::load(file, path, index, section, &may)?
                    }
                    None => None,
                };
                let mut data = match coarse {
                    Some(data) => data,
                    None => load_section(file, index, section)?,
                };
                if let Some(joined) = joined {
                    joined.clear_rockport(&mut data);
                }
                Ok(data)
            }
            Reader::Made(make) => {
                let bytes = (**make)(index).map_err(anyhow::Error::msg)?;
                parse_section(index, &bytes)
            }
        }
    }

    /// The static collision of section `index` alone.
    fn collision(
        &mut self,
        index: usize,
        section: &StreamingSection,
    ) -> anyhow::Result<Vec<blackbox_collision::CollisionPack>> {
        match self {
            Reader::File(_, _, Some(joined)) if joined.holds(index) => joined.collision(index),
            Reader::File(file, _, joined) => {
                let mut packs = super::section::load_collision(file, section)?;
                if let Some(joined) = joined {
                    joined.clear_collision(&mut packs);
                }
                Ok(packs)
            }
            Reader::Made(make) => {
                let bytes = (**make)(index).map_err(anyhow::Error::msg)?;
                blackbox_collision::read_collision_packs(&bytes).map_err(anyhow::Error::from)
            }
        }
    }
}

fn worker(
    source: &Source,
    sections: &[StreamingSection],
    requests: &Mutex<Receiver<Request>>,
    results: &Sender<StreamerEvent>,
    bc_supported: &AtomicBool,
    control: &Control,
) {
    let mut file = match source {
        Source::File(path, joined) => match std::fs::File::open(path) {
            Ok(f) => Reader::File(f, path.as_path().into(), joined.as_deref()),
            Err(e) => {
                log::error!("cannot open {}: {e}", path.display());
                return;
            }
        },
        Source::Made(make) => Reader::Made(make.as_ref()),
    };
    loop {
        let next = requests.lock().map(|rx| rx.recv());
        let Ok(Ok(request)) = next else { return };
        if control.stop.load(Ordering::Relaxed) {
            return;
        }
        if control.skips(&request) {
            continue;
        }
        // Idle channel waiting is excluded; scopes measure each requested read/parse/decode job.
        let _trace = blackbox_trace::scope("Streaming worker: section job");
        // A panic in the readers or in a hook fails that section only: the caller hears of it, and the worker goes on.
        let work = || read_section(&mut file, source, sections, &request, bc_supported, control);
        let event = catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| request.failed("its loader panicked"));
        if results.send(event).is_err() {
            return;
        }
    }
}

/// Do the work `request` asks for.
fn read_section(
    file: &mut Reader,
    source: &Source,
    sections: &[StreamingSection],
    request: &Request,
    bc_supported: &AtomicBool,
    control: &Control,
) -> StreamerEvent {
    let (Request::Full(index) | Request::Collision(index)) = *request;
    let Some(section) = sections.get(index) else { return request.failed("no such section") };
    if let Request::Collision(_) = request {
        let result = file.collision(index, section).map_err(|e| format!("{e:#}"));
        return StreamerEvent::Collision { index, result };
    }
    let may_coarsen = control.may_coarsen.get().map(Box::as_ref);
    let mut data = match file.load(index, section, may_coarsen) {
        Ok(data) => data,
        Err(e) => return request.failed(&format!("{e:#}")),
    };
    data.shared = !section.is_spatial();
    // Replacement textures are read here, where the file's place in the layers is known. A world built in memory has no
    // file, and its maker chooses its textures.
    if let Source::File(path, joined) = source
        && !joined.as_ref().is_some_and(|joined| joined.holds(index))
    {
        crate::texture_packs::apply(path, &mut data.textures);
    }
    if let Some(rewrite) = control.rewrite.get() {
        let _rewrite = blackbox_trace::scope("Streaming worker: section rewrite");
        rewrite(&mut data);
    }
    let _decode = blackbox_trace::scope("Streaming worker: texture decode");
    data.decode_for_upload(bc_supported.load(Ordering::Relaxed));
    if let Some(prepare) = control.prepare.get() {
        let _prepare = blackbox_trace::scope("Streaming worker: placement prep");
        prepare(&mut data);
    }
    StreamerEvent::Loaded(Box::new(data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cancelled_request_is_skipped_until_it_is_requested_again() {
        let control = Control::new(3);
        assert!(!control.skips(&Request::Full(1)));
        control.set_cancelled(1, true);
        assert!(control.skips(&Request::Full(1)));
        assert!(!control.skips(&Request::Full(0)), "only the cancelled section");
        assert!(!control.skips(&Request::Collision(1)), "collision requests are never cancelled");
        control.set_cancelled(1, false);
        assert!(!control.skips(&Request::Full(1)));
    }

    #[test]
    fn cancelling_a_section_the_stream_does_not_have_is_harmless() {
        let control = Control::new(1);
        control.set_cancelled(9, true);
        assert!(!control.skips(&Request::Full(9)));
    }

    #[test]
    fn only_the_first_rewrite_hook_counts() {
        let streamer = Streamer::spawn(PathBuf::from("this-file-does-not-exist.bun"), Vec::new(), 1);
        assert!(streamer.control.rewrite.get().is_none());
        streamer.set_rewrite(Box::new(|data| data.index = 5));
        streamer.set_rewrite(Box::new(|data| data.index = 9));
        let mut data = SectionData {
            index: 0,
            shared: false,
            solids: Vec::new(),
            textures: Vec::new(),
            decoded: Vec::new(),
            finer: Vec::new(),
            anims: Vec::new(),
            scrolls: Vec::new(),
            scenery: Vec::new(),
            spawners: Vec::new(),
            emitters: Vec::new(),
            collision: Vec::new(),
            prepared: None,
        };
        let rewrite = streamer.control.rewrite.get().expect("the hook is set");
        rewrite(&mut data);
        assert_eq!(data.index, 5);
    }

    #[test]
    fn dropping_a_streamer_does_not_work_off_its_queue() {
        // A stream file that cannot be opened ends the workers at once; the drop must still return.
        let streamer = Streamer::spawn(PathBuf::from("this-file-does-not-exist.bun"), Vec::new(), 2);
        for index in 0..1000 {
            streamer.request(index);
        }
        drop(streamer);
    }

    fn section(number: i16) -> StreamingSection {
        StreamingSection {
            name: format!("T{number}"),
            number,
            file_type: 0,
            file_offset: 0,
            size: 0,
            compressed_size: 0,
            perm_size: 0,
            priority: 0,
            center: [0.0, 0.0],
            radius: 1.0,
            checksum: 0,
        }
    }

    /// The next `count` answers of `streamer`, in the order they came. Panics when they take longer than ten seconds.
    fn answers(streamer: &Streamer, count: usize) -> Vec<StreamerEvent> {
        let wait = std::time::Duration::from_secs(10);
        (0..count).map(|_| streamer.results.recv_timeout(wait).expect("an answer to every request")).collect()
    }

    #[test]
    fn a_reader_that_panics_fails_its_section_and_the_worker_goes_on() {
        let reader: Arc<SectionReader> = Arc::new(|index| match index {
            0 => panic!("a broken piece"),
            _ => Ok(Vec::new()),
        });
        let streamer = Streamer::spawn_made(reader, vec![section(1), section(2)], 1);
        streamer.request(0);
        streamer.request_collision(0);
        streamer.request(1);
        let answers = answers(&streamer, 3);
        assert!(matches!(answers[0], StreamerEvent::Failed { index: 0, .. }));
        assert!(matches!(answers[1], StreamerEvent::Collision { index: 0, result: Err(_) }));
        assert!(matches!(&answers[2], StreamerEvent::Loaded(data) if data.index == 1));
    }

    #[test]
    fn a_rewrite_that_panics_fails_its_section_only() {
        let reader: Arc<SectionReader> = Arc::new(|_| Ok(Vec::new()));
        let streamer = Streamer::spawn_made(reader, vec![section(1), section(2)], 1);
        streamer.set_rewrite(Box::new(|data| assert_ne!(data.index, 0, "a broken replacement")));
        streamer.request(0);
        streamer.request(1);
        let answers = answers(&streamer, 2);
        assert!(matches!(answers[0], StreamerEvent::Failed { index: 0, .. }));
        assert!(matches!(&answers[1], StreamerEvent::Loaded(data) if data.index == 1));
    }

    #[test]
    fn a_streamer_with_a_reader_gets_its_sections_from_it() {
        let reader: Arc<SectionReader> = Arc::new(|index| match index {
            0 => Ok(Vec::new()),
            _ => Err("no such piece".to_owned()),
        });
        let streamer = Streamer::spawn_made(reader, vec![section(1), section(2)], 1);
        streamer.request(0);
        streamer.request(1);
        let (mut loaded, mut failed) = (0, 0);
        for _ in 0..5000 {
            while let Some(event) = streamer.poll() {
                match event {
                    StreamerEvent::Loaded(data) => {
                        assert_eq!(data.index, 0);
                        loaded += 1;
                    }
                    StreamerEvent::Failed { index, error } => {
                        assert_eq!(index, 1);
                        assert!(error.contains("no such piece"), "{error}");
                        failed += 1;
                    }
                    StreamerEvent::Collision { .. } => {}
                }
            }
            if loaded + failed == 2 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!((loaded, failed), (1, 1));
    }
}

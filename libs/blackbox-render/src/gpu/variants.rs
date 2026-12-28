//! One pipeline per blend mode, face setting and shading, each built once by whoever needs it first.
//!
//! With nothing in the driver's cache a scene pipeline costs a core up to two seconds, and a full table has hundreds of
//! them, of which the meshes of a scene use a few. So a mesh says which ones it takes when it is made ([`Builder::mark`]),
//! those are built ahead on every core ([`Builder::build_marked`]), and the rest of each table follows on a few threads
//! that yield to everything else ([`Builder::build_rest`]). A draw that comes before its pipeline builds it, or waits for
//! the thread that is building it: it never goes missing and nothing is built twice.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::JoinHandle;

use blackbox_gfx::BlendMode;

use super::cull::{FACES, Face};
use super::parallel;
use super::pipelines::BLEND_ORDER;

/// Slots of a table with one shading: every blend mode for every face setting.
pub(super) const SLOTS: usize = FACES.len() * BLEND_ORDER.len();

/// The slot of a blend mode and face setting. An overlay blends as any other see-through draw does and is only drawn
/// later, so it takes that slot.
pub(super) fn slot(blend: BlendMode, face: Face) -> usize {
    let blend = match blend {
        BlendMode::AlphaOverlay => BlendMode::AlphaBlend,
        blend => blend,
    };
    face.index() * BLEND_ORDER.len() + BLEND_ORDER.iter().position(|&mode| mode == blend).unwrap_or(0)
}

/// The blend mode and face setting of a slot.
pub(super) fn key(slot: usize) -> (BlendMode, Face) {
    (BLEND_ORDER[slot % BLEND_ORDER.len()], FACES[slot / BLEND_ORDER.len() % FACES.len()])
}

/// Whether a slot holds a pipeline: the overlay's own never does.
pub(super) fn used_slot(slot: usize) -> bool {
    key(slot).0 != BlendMode::AlphaOverlay
}

type Make = Box<dyn Fn(usize) -> wgpu::RenderPipeline + Send + Sync>;

/// The pipelines of one shader for one target format.
#[derive(Clone)]
pub(super) struct Variants(Arc<Table>);

struct Table {
    slots: Box<[OnceLock<wgpu::RenderPipeline>]>,
    make: Make,
}

impl Variants {
    fn new(len: usize, make: Make) -> Self {
        Self(Arc::new(Table { slots: (0..len).map(|_| OnceLock::new()).collect(), make }))
    }

    /// The pipeline of a slot, built now when nobody did yet.
    pub(super) fn get(&self, slot: usize) -> &wgpu::RenderPipeline {
        self.0.slots[slot].get_or_init(|| (self.0.make)(slot))
    }

    fn has(&self, slot: usize) -> bool {
        self.0.slots[slot].get().is_some()
    }

    /// How many of its pipelines exist.
    #[cfg(test)]
    pub(super) fn count(&self) -> usize {
        self.0.slots.iter().filter(|slot| slot.get().is_some()).count()
    }
}

/// The draws a table is for. Tables of one kind have the same slots, and a mark counts for all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// The shadings of the scene shader (`pipelines.rs`).
    Scene,
    Glossy,
    Normal,
    Window,
}

/// How soon a table's marked pipelines are needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum When {
    /// By the next frame.
    Now,
    /// Only by a view the coming frames may not have (a mirrored floor): they are the first of the rest.
    Later,
}

struct Listed {
    kind: Kind,
    when: When,
    /// The slots of the kind this table has.
    valid: fn(usize) -> bool,
    table: Variants,
}

/// Knows every table and which slots the meshes use, and builds them.
#[derive(Default)]
pub(super) struct Builder {
    tables: Vec<Listed>,
    marks: Vec<(Kind, usize)>,
    /// A table came after the last [`Self::build_marked`].
    grew: bool,
    /// [`Self::build_rest`] was called: marks and tables that come later go to the threads at once.
    running: bool,
    /// [`Self::ready`] was asked since the last frame: something covers the scene until it says yes.
    asked: bool,
    rest: Rest,
}

impl Builder {
    /// A table of `len` slots, those that `valid` accepts made by `make`. Nothing of it is built yet.
    pub(super) fn table(
        &mut self,
        (kind, when): (Kind, When),
        (len, valid): (usize, fn(usize) -> bool),
        make: impl Fn(usize) -> wgpu::RenderPipeline + Send + Sync + 'static,
    ) -> Variants {
        let table = Variants::new(len, Box::new(make));
        self.tables.push(Listed { kind, when, valid, table: table.clone() });
        self.grew = true;
        table
    }

    /// A mesh draws with this slot of `kind`.
    pub(super) fn mark(&mut self, kind: Kind, slot: usize) {
        if self.marks.contains(&(kind, slot)) {
            return;
        }
        self.marks.push((kind, slot));
        if !self.running {
            return;
        }
        for listed in self.tables.iter().filter(|listed| listed.kind == kind && (listed.valid)(slot)) {
            self.rest.first(Job { table: listed.table.clone(), slot });
        }
    }

    /// Build the marked pipelines of every table that is needed now, on every core.
    pub(super) fn build_marked(&mut self) {
        self.grew = false;
        let wanted: Vec<Job> = self.marked(When::Now).filter(|job| !job.table.has(job.slot)).collect();
        parallel::build(&wanted, |job| {
            job.table.get(job.slot);
        });
    }

    /// [`Self::build_marked`] when a table came since the last one: a frame may draw into a format nobody foresaw.
    pub(super) fn build_new(&mut self) {
        if !self.grew {
            return;
        }
        self.build_marked();
        if self.running {
            self.build_rest();
        }
    }

    /// Leave what is not built yet to the background, the marked ones first.
    pub(super) fn build_rest(&mut self) {
        self.running = true;
        self.grew = false;
        let all = self.tables.iter().flat_map(|listed| {
            let slots = (0..listed.table.0.slots.len()).filter(|&slot| (listed.valid)(slot));
            slots.map(|slot| Job { table: listed.table.clone(), slot })
        });
        let jobs = self.marked(When::Now).chain(self.marked(When::Later)).chain(all);
        self.rest.replace(jobs.filter(|job| !job.table.has(job.slot)).collect());
    }

    /// Whether every marked pipeline that is needed soon exists. If not, the threads hurry until it does.
    pub(super) fn ready(&mut self) -> bool {
        self.asked = true;
        let ready = !self.running || self.marked(When::Now).all(|job| job.table.has(job.slot));
        self.rest.hurry(!ready);
        ready
    }

    /// Before a frame: a table that came since the last one is built now, or left to the threads while the scene is covered.
    pub(super) fn before_frame(&mut self) {
        match std::mem::take(&mut self.asked) && self.grew {
            true => self.build_rest(),
            false => self.build_new(),
        }
    }

    fn marked(&self, when: When) -> impl Iterator<Item = Job> + '_ {
        self.tables.iter().filter(move |listed| listed.when == when).flat_map(|listed| {
            let own = move |&&(kind, slot): &&(Kind, usize)| kind == listed.kind && (listed.valid)(slot);
            self.marks.iter().filter(own).map(|&(_, slot)| Job { table: listed.table.clone(), slot })
        })
    }
}

/// One pipeline to build.
struct Job {
    table: Variants,
    slot: usize,
}

#[derive(Default)]
struct Queue {
    jobs: VecDeque<Job>,
    /// Threads that still take jobs.
    working: usize,
    /// Somebody waits for them: they take most of the cores.
    hurry: bool,
}

impl Queue {
    /// How many threads may work: a quarter of the cores while a game runs, which wins these too when it wants them.
    fn most(&self) -> usize {
        let cores = parallel::cores();
        match self.hurry {
            true => cores.saturating_sub(2).max(1),
            false => cores.div_ceil(4),
        }
    }
}

/// The threads that build the rest. They end when nothing is left, and are started again for more.
#[derive(Default)]
struct Rest {
    queue: Arc<Mutex<Queue>>,
    threads: Vec<JoinHandle<()>>,
}

fn locked(queue: &Mutex<Queue>) -> MutexGuard<'_, Queue> {
    queue.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Rest {
    fn replace(&mut self, jobs: VecDeque<Job>) {
        locked(&self.queue).jobs = jobs;
        self.start();
    }

    /// Put a job before all others.
    fn first(&mut self, job: Job) {
        locked(&self.queue).jobs.push_front(job);
        self.start();
    }

    fn hurry(&mut self, hurry: bool) {
        if std::mem::replace(&mut locked(&self.queue).hurry, hurry) != hurry && hurry {
            self.start();
        }
    }

    fn start(&mut self) {
        self.threads.retain(|thread| !thread.is_finished());
        let mut queue = locked(&self.queue);
        let start = queue.most().saturating_sub(queue.working).min(queue.jobs.len());
        for _ in 0..start {
            let shared = self.queue.clone();
            let thread = std::thread::Builder::new().name("pipelines".to_owned()).spawn(move || work(&shared));
            let Ok(thread) = thread else { break };
            queue.working += 1;
            self.threads.push(thread);
        }
    }
}

impl Drop for Rest {
    /// The driver must not be left in the middle of a pipeline: wait for the ones in hand.
    fn drop(&mut self) {
        locked(&self.queue).jobs.clear();
        self.threads.iter().for_each(super::thread_priority::finish_soon);
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

fn work(shared: &Mutex<Queue>) {
    super::thread_priority::yield_to_others();
    loop {
        let job = {
            let mut queue = locked(shared);
            let next = if queue.working > queue.most() { None } else { queue.jobs.pop_front() };
            let Some(job) = next else {
                queue.working -= 1;
                return;
            };
            job
        };
        job.table.get(job.slot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slot_and_its_key_belong_together_and_an_overlay_blends_as_the_others() {
        for at in (0..SLOTS).filter(|&at| used_slot(at)) {
            let (blend, face) = key(at);
            assert_eq!(slot(blend, face), at);
        }
        assert_eq!((0..SLOTS).filter(|&at| used_slot(at)).count(), FACES.len() * (BLEND_ORDER.len() - 1));
        assert_eq!(slot(BlendMode::AlphaOverlay, Face::Front), slot(BlendMode::AlphaBlend, Face::Front));
    }
}

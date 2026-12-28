//! Work on another thread, so that the window never stands still.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui::Context;

/// How far a long job is, and the player's wish to stop it.
#[derive(Debug, Default)]
pub struct Progress {
    done: AtomicU64,
    total: AtomicU64,
    stop: AtomicBool,
    phase: AtomicU64,
}

impl Progress {
    /// Start a new item in a batch. Keep any cancellation request.
    pub fn next_item(&self) {
        self.phase.store(0, Ordering::Relaxed);
        self.total.store(0, Ordering::Relaxed);
    }

    pub fn phase(&self) -> u64 {
        self.phase.load(Ordering::Relaxed)
    }

    pub fn set_total(&self, total: u64) {
        self.phase.fetch_add(1, Ordering::Relaxed);
        self.done.store(0, Ordering::Relaxed);
        self.total.store(total, Ordering::Relaxed);
    }

    pub fn add(&self, amount: u64) {
        self.done.fetch_add(amount, Ordering::Relaxed);
    }

    /// The part that is done, 0 to 1. `None` while the size of the job is not known.
    pub fn part(&self) -> Option<f32> {
        let total = self.total.load(Ordering::Relaxed);
        (total > 0).then(|| (self.done.load(Ordering::Relaxed) as f64 / total as f64).min(1.0) as f32)
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

/// A job that is running. It gives its result once.
pub struct Job<T> {
    result: Receiver<T>,
    pub progress: Arc<Progress>,
}

impl<T: Send + 'static> Job<T> {
    /// Run `work` on a thread of its own, and wake the window when it is done.
    pub fn start(ctx: &Context, work: impl FnOnce(&Progress) -> T + Send + 'static) -> Self {
        let (sender, result) = channel();
        let progress = Arc::new(Progress::default());
        let (shared, ctx) = (Arc::clone(&progress), ctx.clone());
        std::thread::spawn(move || {
            // The window may be gone by now; then nobody wants the result.
            let _ = sender.send(work(&shared));
            ctx.request_repaint();
        });
        Self { result, progress }
    }

    /// The result, once the job is done. `Some(None)` when it ended without one (it panicked).
    pub(crate) fn poll(&self) -> Option<Option<T>> {
        match self.result.try_recv() {
            Ok(result) => Some(Some(result)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(None),
        }
    }
}

/// Take the result of the job in `slot` when it is done, and empty the slot.
pub fn take<T: Send + 'static>(slot: &mut Option<Job<T>>) -> Option<T> {
    let result = slot.as_ref()?.poll()?;
    *slot = None;
    result
}

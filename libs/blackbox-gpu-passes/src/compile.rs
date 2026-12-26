//! The one way these passes and the renderers built on them make a pipeline, so a program can say how far its shaders
//! are ([`progress`]) and a trace shows what each pipeline cost.
//!
//! With nothing in the driver's cache a pipeline takes from a few milliseconds to a few seconds of one core.

use std::sync::atomic::{AtomicU32, Ordering};

static BUILT: AtomicU32 = AtomicU32::new(0);
static EXPECTED: AtomicU32 = AtomicU32::new(0);

/// How many pipelines the program made, and how many it knows of.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    /// Pipelines made so far.
    pub built: u32,
    /// `built` and the pipelines that are announced ([`expect`]) but not made yet. It grows as more work is found.
    pub known: u32,
}

/// How far the program's pipelines are.
pub fn progress() -> Progress {
    let built = BUILT.load(Ordering::Relaxed);
    Progress { built, known: built.saturating_add(EXPECTED.load(Ordering::Relaxed)) }
}

/// Announce `count` pipelines that are made after this call; each one takes itself off with [`Expected::made`].
pub fn expect(count: usize) -> Expected {
    let count = u32::try_from(count).unwrap_or(u32::MAX);
    EXPECTED.fetch_add(count, Ordering::Relaxed);
    Expected(AtomicU32::new(count))
}

/// The pipelines of one announcement that are still to come.
#[derive(Debug)]
#[must_use = "the announcement ends when it is dropped"]
pub struct Expected(AtomicU32);

impl Expected {
    /// One of the announced pipelines exists now.
    pub fn made(&self) {
        if self.0.try_update(Ordering::Relaxed, Ordering::Relaxed, |left| left.checked_sub(1)).is_ok() {
            EXPECTED.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

impl Drop for Expected {
    fn drop(&mut self) {
        EXPECTED.fetch_sub(*self.0.get_mut(), Ordering::Relaxed);
    }
}

/// `wgpu::Device::create_render_pipeline`, counted and traced.
pub fn render(device: &wgpu::Device, desc: &wgpu::RenderPipelineDescriptor<'_>) -> wgpu::RenderPipeline {
    counted(desc.label, || device.create_render_pipeline(desc))
}

/// `wgpu::Device::create_compute_pipeline`, counted and traced.
pub fn compute(device: &wgpu::Device, desc: &wgpu::ComputePipelineDescriptor<'_>) -> wgpu::ComputePipeline {
    counted(desc.label, || device.create_compute_pipeline(desc))
}

fn counted<T>(label: Option<&str>, make: impl FnOnce() -> T) -> T {
    let _trace = blackbox_trace::scope("Pipeline: compile");
    let started = std::time::Instant::now();
    let made = make();
    BUILT.fetch_add(1, Ordering::Relaxed);
    crate::pipeline_cache::made_one();
    if blackbox_trace::global().recording() {
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        blackbox_trace::global().note("Pipeline", &format!("{ms:.1} ms {}", label.unwrap_or("unnamed")));
    }
    made
}

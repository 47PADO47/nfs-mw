//! What happens to wgpu errors nothing else handles. They are fatal, as they are by default.

use std::sync::{Arc, OnceLock};

static OUT_OF_MEMORY: OnceLock<fn()> = OnceLock::new();

/// `handler` is called when the graphics card has no memory left, on the thread that asked for it and with no lock of
/// wgpu held. It should end the process: the renderer cannot go on, and dropping it may wait for minutes. The first
/// handler stays; without one the error panics like the others.
pub fn on_out_of_memory(handler: fn()) {
    let _ = OUT_OF_MEMORY.set(handler);
}

pub(super) fn watch(device: &wgpu::Device) {
    device.on_uncaptured_error(Arc::new(uncaptured));
}

fn uncaptured(error: wgpu::Error) {
    log::error!("wgpu error: {error}");
    if let (wgpu::Error::OutOfMemory { .. }, Some(handler)) = (&error, OUT_OF_MEMORY.get()) {
        handler();
    }
    panic!("wgpu error: {error}\n");
}

/// Goes through what a full graphics card goes through, for tests.
#[doc(hidden)]
pub fn simulate_out_of_memory() {
    uncaptured(wgpu::Error::OutOfMemory { source: "simulated".into() });
}

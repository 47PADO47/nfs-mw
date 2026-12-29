//! FSR 4 through AMD's FidelityFX API, on Direct3D 12 and Radeon graphics.
#![allow(unsafe_code, reason = "FidelityFX and wgpu HAL expose native Direct3D 12 handles through FFI")]
mod api;
mod commands;
mod denoiser;
mod denoiser_api;
mod pass;
#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

pub(in crate::gpu) use denoiser::{Camera, Denoiser, Images, Regeneration, Runtime as DenoiserRuntime};
pub(in crate::gpu) use pass::Fsr4Pass;

/// The PCI vendor of AMD.
const AMD: u32 = 0x1002;

pub(in crate::gpu) struct Runtime {
    entry: api::Entry,
    /// Set when a context or a dispatch failed: the renderer then drops the upscaler.
    pub(in crate::gpu) failed: Arc<AtomicBool>,
}

impl Runtime {
    /// The runtime when this is a Radeon under Direct3D 12, AMD's DLLs are next to the program and they have FSR 4
    /// for this card.
    pub(in crate::gpu) fn load(adapter: &wgpu::AdapterInfo, device: &wgpu::Device) -> Option<Self> {
        if adapter.backend != wgpu::Backend::Dx12 || adapter.vendor != AMD {
            return None;
        }
        match api::Entry::load() {
            // An older Radeon is offered FSR 3 by these DLLs, which the renderer has itself.
            Ok(entry) if entry.has_fsr4(device) => Some(Self { entry, failed: Arc::default() }),
            Ok(_) => None,
            Err(error) => {
                log::info!("FSR 4 unavailable: {error}");
                None
            }
        }
    }
}

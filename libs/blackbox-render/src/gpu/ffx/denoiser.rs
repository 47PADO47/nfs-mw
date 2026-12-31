//! AMD FSR Ray Regeneration for the bounced light: one context for one size, and its dispatch in the middle of the
//! frame.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use glam::{Mat4, Vec2, Vec3};
use windows::core::Interface;

use super::api::{self, Entry, Header, Resource, Size};
use super::commands::Commands;
use super::denoiser_api as sdk;
use crate::gpu::pending::PendingCommands;

/// Whether this renderer has the denoiser, looked up when first asked for.
#[derive(Default)]
pub(in crate::gpu) struct Regeneration {
    entry: Option<Option<Entry>>,
    /// Set when a context or a dispatch failed: the present filter then stays.
    failed: Arc<AtomicBool>,
}

impl Regeneration {
    /// The denoiser's entry points when this is a Radeon under Direct3D 12, AMD's DLLs are there and nothing failed.
    pub fn runtime(&mut self, adapter: &wgpu::Adapter, device: &wgpu::Device) -> Option<Runtime> {
        let entry = *self.entry.get_or_insert_with(|| match load(&adapter.get_info(), device) {
            Ok(entry) => Some(entry),
            Err(error) => {
                log::info!("Ray Regeneration unavailable: {error}");
                None
            }
        });
        let entry = entry.filter(|_| !self.failed.load(Ordering::Acquire))?;
        Some(Runtime { entry, failed: self.failed.clone() })
    }
}

fn load(adapter: &wgpu::AdapterInfo, device: &wgpu::Device) -> Result<Entry, String> {
    if adapter.backend != wgpu::Backend::Dx12 || adapter.vendor != super::AMD {
        return Err("it needs a Radeon under Direct3D 12".into());
    }
    let entry = Entry::load()?;
    match entry.versions(device, sdk::EFFECT).is_empty() {
        true => Err("no amd_fidelityfx_denoiser_dx12.dll for this card".into()),
        false => Ok(entry),
    }
}

pub(in crate::gpu) struct Runtime {
    entry: Entry,
    failed: Arc<AtomicBool>,
}

impl Runtime {
    pub fn fail(&self, error: &str) {
        log::error!("Ray Regeneration disabled: {error}");
        self.failed.store(true, Ordering::Release);
    }
}

/// The images of one dispatch, all of the context's size.
pub(in crate::gpu) struct Images<'a> {
    pub linear_depth: &'a wgpu::TextureView,
    pub motion: &'a wgpu::TextureView,
    pub normals: &'a wgpu::TextureView,
    pub specular_albedo: &'a wgpu::TextureView,
    pub diffuse_albedo: &'a wgpu::TextureView,
    /// Light in RGB, the length of the ray in alpha.
    pub signal: &'a wgpu::TextureView,
    pub output: &'a wgpu::TextureView,
}

/// The camera of one dispatch.
pub(in crate::gpu) struct Camera {
    pub view: Mat4,
    pub projection: Mat4,
    /// Last frame's position minus this frame's.
    pub moved: Vec3,
    /// Sub-pixel jitter in pixels of the images.
    pub jitter: Vec2,
    pub reset: bool,
}

pub(in crate::gpu) struct Denoiser {
    device: wgpu::Device,
    entry: Entry,
    context: api::Context,
    commands: Commands,
    size: (u32, u32),
    frames: u32,
}

// SAFETY: the context is an opaque handle used by one thread at a time, through `&mut` or `Drop`.
unsafe impl Send for Denoiser {}
// SAFETY: nothing reads the context through a shared reference.
unsafe impl Sync for Denoiser {}

fn resource(view: &wgpu::TextureView, format: u32, usage: u32, state: u32) -> Result<Resource, String> {
    let texture = view.texture();
    // SAFETY: the native handle is borrowed from a live wgpu texture and never released here.
    let hal = unsafe { texture.as_hal::<wgpu::hal::api::Dx12>() }.ok_or("no Direct3D 12 image")?;
    // SAFETY: as above.
    let raw = unsafe { hal.raw_resource() }.as_raw();
    Ok(Resource::texture(raw, (texture.width(), texture.height()), format, usage, state))
}

impl Denoiser {
    pub fn new(
        runtime: &Runtime,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: (u32, u32),
    ) -> Result<Self, String> {
        // SAFETY: the raw handles are cloned (reference counted) and outlive the borrow.
        let hal = unsafe { device.as_hal::<wgpu::hal::api::Dx12>() }.ok_or("no Direct3D 12 device")?;
        // SAFETY: as above.
        let raw_queue = unsafe { queue.as_hal::<wgpu::hal::api::Dx12>() }.ok_or("no Direct3D 12 queue")?;
        let commands = Commands::new(hal.raw_device(), raw_queue.as_raw()).map_err(|e| e.to_string())?;
        let mut backend =
            api::CreateBackendDx12 { header: Header::new(api::CREATE_BACKEND_DX12), device: hal.raw_device().as_raw() };
        let mut create = sdk::Create {
            header: Header::new(sdk::CREATE),
            version: sdk::VERSION,
            max_render: Size { width: size.0, height: size.1 },
            signals: sdk::SIGNAL_INDIRECT_DIFFUSE,
            checkerboard_signals: 0,
            flags: 0,
        };
        create.header.next = &mut backend.header;
        let mut context: api::Context = std::ptr::null_mut();
        // SAFETY: the chain of descriptions lives across the call and matches the headers.
        let result = unsafe { (runtime.entry.create)(&mut context, &mut create.header, std::ptr::null()) };
        if result != 0 {
            return Err(format!("ffxCreateContext failed ({result})"));
        }
        log::info!("Ray Regeneration: denoising bounced light at {}x{}", size.0, size.1);
        Ok(Self { device: device.clone(), entry: runtime.entry, context, commands, size, frames: 0 })
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Frames denoised by this context.
    #[cfg(test)]
    pub fn frames(&self) -> u32 {
        self.frames
    }

    /// Submit what `pending` and `encoder` hold, then denoise; `encoder` comes back fresh for the rest of the frame.
    pub fn dispatch(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pending: &PendingCommands,
        images: &Images<'_>,
        camera: &Camera,
    ) -> Result<(), String> {
        let read = api::STATE_PIXEL_COMPUTE_READ;
        let sampled = |view, format| resource(view, format, api::USAGE_READ_ONLY, read);
        let mut signal = sdk::Signal {
            header: Header::new(sdk::DISPATCH_INDIRECT_DIFFUSE),
            input: sampled(images.signal, api::FORMAT_R16G16B16A16_FLOAT)?,
            output: resource(
                images.output,
                api::FORMAT_R16G16B16A16_FLOAT,
                api::USAGE_UAV,
                api::STATE_UNORDERED_ACCESS,
            )?,
            checkerboard_origin: 0,
        };
        let reset = if camera.reset || self.frames == 0 { sdk::DISPATCH_RESET } else { 0 };
        let mut dispatch = sdk::Dispatch {
            header: Header::new(sdk::DISPATCH),
            command_list: std::ptr::null_mut(),
            linear_depth: sampled(images.linear_depth, api::FORMAT_R32_FLOAT)?,
            motion_vectors: sampled(images.motion, api::FORMAT_R16G16B16A16_FLOAT)?,
            normals: sampled(images.normals, api::FORMAT_R16G16B16A16_FLOAT)?,
            specular_albedo: sampled(images.specular_albedo, sdk::FORMAT_R8G8B8A8_UNORM)?,
            diffuse_albedo: sampled(images.diffuse_albedo, sdk::FORMAT_R8G8B8A8_UNORM)?,
            // The motion image is in NDC with y up; its depth delta is already linear.
            motion_vector_scale: [0.5, -0.5, 1.0],
            jitter_offsets: camera.jitter.to_array(),
            camera_position_delta: camera.moved.to_array(),
            view: camera.view.to_cols_array(),
            projection: camera.projection.to_cols_array(),
            // The sky has depth zero and stays as it is.
            linear_depth_bounds: [0.001, 100_000.0],
            render_size: Size { width: self.size.0, height: self.size.1 },
            frame_index: self.frames,
            // The albedo is 0 or 1, which every encoding leaves as it is.
            flags: reset,
        };
        let views = [
            images.linear_depth,
            images.motion,
            images.normals,
            images.specular_albedo,
            images.diffuse_albedo,
            images.signal,
            images.output,
        ];
        encoder.transition_resources(
            std::iter::empty(),
            views.iter().map(|&view| wgpu::TextureTransition {
                texture: view.texture(),
                selector: None,
                state: match view == images.output {
                    true => wgpu::TextureUses::STORAGE_READ_WRITE,
                    false => wgpu::TextureUses::RESOURCE,
                },
            }),
        );
        // wgpu's work so far goes first, in order, then our list, then the rest of the frame on a fresh encoder.
        let next = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        let before = std::mem::replace(encoder, next).finish();
        queue.submit(pending.take_all().into_iter().chain(std::iter::once(before)));
        let (entry, context) = (self.entry, &mut self.context);
        let ran = self.commands.run(|list| {
            dispatch.command_list = list.as_raw();
            dispatch.header.next = &mut signal.header;
            // SAFETY: the images are in the states named above and live until the submission below completes.
            let result = unsafe { (entry.dispatch)(context, &dispatch.header) };
            match result {
                0 => Ok(()),
                _ => Err(format!("ffxDispatch failed ({result})")),
            }
        });
        // A wgpu submission after ours retires the keepalives only when the GPU has passed our list.
        queue.submit([]);
        let keepalive: Vec<_> = views.iter().map(|&view| view.clone()).collect();
        queue.on_submitted_work_done(move || drop(keepalive));
        ran?;
        self.frames = self.frames.wrapping_add(1);
        Ok(())
    }
}

impl Drop for Denoiser {
    fn drop(&mut self) {
        if let Err(error) = self.device.poll(wgpu::PollType::wait_indefinitely()) {
            log::error!("Ray Regeneration: the GPU could not be drained: {error}");
        }
        // SAFETY: the GPU was drained above.
        let result = unsafe { (self.entry.destroy)(&mut self.context, std::ptr::null()) };
        if result != 0 {
            log::warn!("Ray Regeneration: ffxDestroyContext failed ({result})");
        }
    }
}

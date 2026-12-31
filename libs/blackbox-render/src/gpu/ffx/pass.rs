//! FSR 4 as the first link of the post chain. It reads what the FSR 3 port reads (jittered HDR colour, depth and
//! motion vectors at the render size) and lets AMD's DLL upscale them. Because these are real FidelityFX API calls,
//! the driver and tools that hook them see the game's upscaler.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::core::Interface;

use super::Runtime;
use super::api::{self, Entry, Header, Resource, Size};
use super::commands::Commands;
use crate::gpu::post::resolve::Resolve;
use crate::gpu::post::{Extent, PassContext, PassIo, PostPass};
use crate::gpu::temporal::TemporalFrame;

/// A FidelityFX upscaling context for one output size.
struct Feature {
    entry: Entry,
    context: api::Context,
    size: (u32, u32),
    output: wgpu::TextureView,
}

// SAFETY: the context is an opaque handle used by one thread at a time, through `&mut` or `Drop`.
unsafe impl Send for Feature {}
// SAFETY: nothing reads the context through a shared reference.
unsafe impl Sync for Feature {}

unsafe extern "C" fn message(kind: u32, text: *const u16) {
    if text.is_null() {
        return;
    }
    // SAFETY: the SDK passes a terminated wide string that lives for this call.
    let text = unsafe { windows::core::PCWSTR(text).to_string() }.unwrap_or_default();
    match kind {
        0 => log::error!("FSR: {text}"),
        _ => log::warn!("FSR: {text}"),
    }
}

impl Feature {
    fn new(entry: Entry, device: &wgpu::Device, size: (u32, u32)) -> Result<Self, String> {
        // SAFETY: the raw device is borrowed only for the duration of the call.
        let hal = unsafe { device.as_hal::<wgpu::hal::api::Dx12>() }.ok_or("FSR 4 needs Direct3D 12")?;
        let mut version =
            api::CreateVersion { header: Header::new(api::CREATE_UPSCALE_VERSION), version: api::UPSCALER_VERSION };
        let mut backend =
            api::CreateBackendDx12 { header: Header::new(api::CREATE_BACKEND_DX12), device: hal.raw_device().as_raw() };
        backend.header.next = &mut version.header;
        let max = Size { width: size.0, height: size.1 };
        let mut create = api::CreateUpscale {
            header: Header::new(api::CREATE_UPSCALE),
            // The scene is drawn in the display's encoding, as the original does it. Taken as linear, it comes out darker.
            flags: api::HDR | api::DEPTH_INVERTED | api::DEPTH_INFINITE | api::AUTO_EXPOSURE | api::NON_LINEAR,
            max_render: max,
            max_upscale: max,
            message: Some(message),
        };
        create.header.next = &mut backend.header;
        let mut context: api::Context = std::ptr::null_mut();
        // SAFETY: the chain of descriptions lives across the call and matches the headers.
        let result = unsafe { (entry.create)(&mut context, &mut create.header, std::ptr::null()) };
        if result != 0 {
            return Err(format!("ffxCreateContext failed ({result})"));
        }
        let provider = entry.provider(&mut context).unwrap_or_else(|| "unknown".into());
        log::info!("FSR 4: upscaler provider {provider} at {}x{}", size.0, size.1);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("FSR 4 output"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        Ok(Self { entry, context, size, output: texture.create_view(&Default::default()) })
    }
}

impl Drop for Feature {
    fn drop(&mut self) {
        // SAFETY: the owner drained the GPU before letting go of the feature.
        let result = unsafe { (self.entry.destroy)(&mut self.context, std::ptr::null()) };
        if result != 0 {
            log::warn!("FSR 4: ffxDestroyContext failed ({result})");
        }
    }
}

/// wgpu does not see what the DLL writes. It would clear a new output image just before the chain reads it, and the
/// first frame would be black; an image that wgpu cleared itself is left alone.
fn clear(encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("FSR 4 output"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
}

fn resource(view: &wgpu::TextureView, format: u32, usage: u32, state: u32) -> Result<Resource, String> {
    let texture = view.texture();
    // SAFETY: the native handle is borrowed from a live wgpu texture and never released here.
    let hal = unsafe { texture.as_hal::<wgpu::hal::api::Dx12>() }.ok_or("FSR 4 needs Direct3D 12 images")?;
    // SAFETY: as above.
    let raw = unsafe { hal.raw_resource() }.as_raw();
    Ok(Resource::texture(raw, (texture.width(), texture.height()), format, usage, state))
}

pub(in crate::gpu) struct Fsr4Pass {
    device: wgpu::Device,
    entry: Entry,
    failed: Arc<AtomicBool>,
    feature: Option<Feature>,
    commands: Option<Commands>,
    copy: Resolve,
    frames: u64,
}

impl Fsr4Pass {
    pub(in crate::gpu) fn new(device: &wgpu::Device, cache: Option<&wgpu::PipelineCache>, runtime: &Runtime) -> Self {
        Self {
            device: device.clone(),
            entry: runtime.entry,
            failed: runtime.failed.clone(),
            feature: None,
            commands: None,
            copy: Resolve::new(device, cache),
            frames: 0,
        }
    }

    fn drain(&self) {
        if let Err(error) = self.device.poll(wgpu::PollType::wait_indefinitely()) {
            log::error!("FSR 4: the GPU could not be drained: {error}");
        }
    }

    fn upscale(
        &mut self,
        ctx: &PassContext<'_>,
        io: &PassIo<'_>,
        frame: &TemporalFrame,
        motion: &wgpu::TextureView,
        encoder: &mut wgpu::CommandEncoder,
    ) -> Result<wgpu::TextureView, String> {
        if self.feature.as_ref().is_none_or(|feature| feature.size != io.output_size) {
            self.drain();
            self.feature = None;
            let feature = Feature::new(self.entry, ctx.device, io.output_size)?;
            clear(encoder, &feature.output);
            self.feature = Some(feature);
        }
        if self.commands.is_none() {
            // SAFETY: the raw handles are cloned (reference counted) and outlive the borrow.
            let device = unsafe { ctx.device.as_hal::<wgpu::hal::api::Dx12>() }.ok_or("no Direct3D 12 device")?;
            let queue = unsafe { ctx.queue.as_hal::<wgpu::hal::api::Dx12>() }.ok_or("no Direct3D 12 queue")?;
            self.commands = Some(Commands::new(device.raw_device(), queue.as_raw()).map_err(|e| e.to_string())?);
        }
        let (Some(feature), Some(commands)) = (&mut self.feature, &mut self.commands) else {
            return Err("FSR 4 is not set up".into());
        };
        let views = [io.input, &ctx.scene.depth_view, motion, &feature.output];
        let read = api::STATE_PIXEL_COMPUTE_READ;
        let write = api::STATE_UNORDERED_ACCESS;
        let mut dispatch = api::DispatchUpscale {
            header: Header::new(api::DISPATCH_UPSCALE),
            command_list: std::ptr::null_mut(),
            color: resource(views[0], api::FORMAT_R16G16B16A16_FLOAT, api::USAGE_READ_ONLY, read)?,
            depth: resource(views[1], api::FORMAT_R32_FLOAT, api::USAGE_DEPTH, read)?,
            motion_vectors: resource(views[2], api::FORMAT_R16G16_FLOAT, api::USAGE_READ_ONLY, read)?,
            exposure: Resource::NONE,
            reactive: Resource::NONE,
            transparency_and_composition: Resource::NONE,
            output: resource(views[3], api::FORMAT_R16G16B16A16_FLOAT, api::USAGE_UAV, write)?,
            jitter_offset: frame.jitter.to_array(),
            motion_vector_scale: fsr3_wgpu::motion_vector_scale_ndc(glam::UVec2::from(io.input_size)).to_array(),
            render_size: Size { width: io.input_size.0, height: io.input_size.1 },
            upscale_size: Size { width: io.output_size.0, height: io.output_size.1 },
            enable_sharpening: frame.sharpness.is_some(),
            sharpness: frame.sharpness.unwrap_or(0.0),
            frame_time_delta: frame.delta_time * 1000.0,
            pre_exposure: 1.0,
            reset: frame.reset,
            // Reverse-Z with no far plane: the SDK wants the far value in `near` and the near plane in `far`.
            camera_near: f32::MAX,
            camera_far: frame.near,
            camera_fov_y: frame.fov_y,
            // The world is in metres.
            view_space_to_meters: 1.0,
            flags: api::NON_LINEAR_SRGB,
        };
        encoder.transition_resources(
            std::iter::empty(),
            views.iter().enumerate().map(|(i, view)| wgpu::TextureTransition {
                texture: view.texture(),
                selector: None,
                state: match i {
                    3 => wgpu::TextureUses::STORAGE_READ_WRITE,
                    _ => wgpu::TextureUses::RESOURCE,
                },
            }),
        );
        // wgpu's work so far goes first, then our list, then the rest of the chain on a fresh encoder.
        let next = ctx.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("after FSR 4") });
        let before = std::mem::replace(encoder, next).finish();
        let queued = ctx.prefix.map(|prefix| prefix.take_all()).unwrap_or_default();
        ctx.queue.submit(queued.into_iter().chain(std::iter::once(before)));
        let (entry, context) = (feature.entry, &mut feature.context);
        let ran = commands.run(|list| {
            dispatch.command_list = list.as_raw();
            // SAFETY: the images are in the states named above and live until the submission below completes.
            let result = unsafe { (entry.dispatch)(context, &dispatch.header) };
            match result {
                0 => Ok(()),
                _ => Err(format!("ffxDispatch failed ({result})")),
            }
        });
        // A wgpu submission after ours retires the keepalives only when the GPU has passed our list.
        ctx.queue.submit([]);
        let keepalive: Vec<_> = views.iter().map(|&view| view.clone()).collect();
        ctx.queue.on_submitted_work_done(move || drop(keepalive));
        ran?;
        self.frames += 1;
        if self.frames == 1 || self.frames.is_multiple_of(1000) {
            log::debug!("FSR 4: {} frames upscaled", self.frames);
        }
        Ok(feature.output.clone())
    }
}

impl Drop for Fsr4Pass {
    fn drop(&mut self) {
        self.drain();
        self.commands = None;
        self.feature = None;
    }
}

impl PostPass for Fsr4Pass {
    fn name(&self) -> &'static str {
        "fsr4"
    }

    fn extent(&self) -> Extent {
        Extent::Output
    }

    fn encode(&mut self, ctx: &PassContext<'_>, io: &PassIo<'_>, encoder: &mut wgpu::CommandEncoder) {
        let (Some(frame), Some(motion)) = (ctx.temporal, ctx.scene.motion.as_ref()) else {
            return self.copy.encode(ctx, io, encoder);
        };
        if ctx.warming || self.failed.load(Ordering::Acquire) {
            return self.copy.encode(ctx, io, encoder);
        }
        let result = match self.upscale(ctx, io, frame, &motion.view, encoder) {
            Ok(result) => result,
            Err(error) => {
                log::error!("FSR 4 disabled: {error}");
                self.failed.store(true, Ordering::Release);
                return self.copy.encode(ctx, io, encoder);
            }
        };
        let io = PassIo {
            input: &result,
            input_size: io.output_size,
            output: io.output,
            output_format: io.output_format,
            output_size: io.output_size,
        };
        self.copy.encode(ctx, &io, encoder);
    }
}

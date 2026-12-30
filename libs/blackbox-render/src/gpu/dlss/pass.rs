//! DLSS Super Resolution/DLAA, or Ray Reconstruction when the frame brings its guides, before bloom, colour grading
//! and the full-resolution UI.
use super::super::post::resolve::Resolve;
use super::super::post::{Extent, PassContext, PassIo, PostPass};
use super::native;
use super::reconstruction::Guides;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub(in crate::gpu) struct DlssPass {
    device: wgpu::Device,
    mode: u32,
    output: Option<wgpu::TextureView>,
    copy: Resolve,
    failed: Arc<AtomicBool>,
    reconstruction_failed: Arc<AtomicBool>,
    size: (u32, u32),
    /// Made by the first frame that Ray Reconstruction draws.
    guides: Option<Guides>,
    /// The last frame went through Ray Reconstruction; `None` before the first one.
    reconstructed: Option<bool>,
    /// The Ray Reconstruction model of the last frame, and whether it had the reflection distance.
    preset: u32,
    mirrored: bool,
}

impl DlssPass {
    pub(in crate::gpu) fn new(
        device: &wgpu::Device,
        quality: blackbox_gfx::UpscaleQuality,
        cache: Option<&wgpu::PipelineCache>,
        runtime: &super::Runtime,
    ) -> Self {
        Self {
            device: device.clone(),
            mode: super::mode(quality),
            output: None,
            copy: Resolve::new(device, cache),
            failed: runtime.failed.clone(),
            reconstruction_failed: runtime.reconstruction_failed.clone(),
            size: (0, 0),
            guides: None,
            reconstructed: None,
            preset: 0,
            mirrored: false,
        }
    }

    /// Free the SDK resources of the feature that drew last.
    fn release(&mut self) {
        if let Some(reconstructed) = self.reconstructed.take() {
            native::release(&self.device, reconstructed);
        }
    }

    /// Denoise and upscale with Ray Reconstruction. `false` when the frame has no guides or the SDK refused.
    fn reconstruct(
        &mut self,
        ctx: &PassContext<'_>,
        io: &PassIo<'_>,
        encoder: &mut wgpu::CommandEncoder,
        motion: &wgpu::TextureView,
        result: &wgpu::TextureView,
    ) -> bool {
        let (Some(frame), Some(surfaces)) = (ctx.temporal, ctx.guides) else { return false };
        let Some(material) = &surfaces.material else { return false };
        if self.reconstruction_failed.load(Ordering::Acquire) {
            return false;
        }
        // A new model or another set of images starts without the history of the previous one.
        let mirrored = surfaces.mirror.is_some();
        if self.reconstructed == Some(false) || self.preset != ctx.reconstruction_preset || self.mirrored != mirrored {
            self.release();
        }
        let guides = self.guides.get_or_insert_with(|| Guides::new(ctx.device));
        let [normals, diffuse, specular, distance] = guides.encode(ctx, encoder, surfaces, material, frame);
        let views = [io.input, &ctx.scene.depth_view, motion, result, normals, diffuse, specular, distance];
        let views = if mirrored { &views[..] } else { &views[..7] };
        (self.reconstructed, self.preset, self.mirrored) = (Some(true), ctx.reconstruction_preset, mirrored);
        let mode = (self.mode, self.preset);
        let evaluated = native::evaluate(ctx.device, ctx.queue, encoder, views, frame, mode, ctx.prefix);
        if let Err(error) = evaluated {
            log::error!("DLSS Ray Reconstruction disabled: {error}");
            self.reconstruction_failed.store(true, Ordering::Release);
            return false;
        }
        true
    }
}

impl Drop for DlssPass {
    fn drop(&mut self) {
        self.release();
    }
}

impl PostPass for DlssPass {
    fn name(&self) -> &'static str {
        "dlss"
    }
    fn extent(&self) -> Extent {
        Extent::Output
    }
    fn encode(&mut self, ctx: &PassContext<'_>, io: &PassIo<'_>, encoder: &mut wgpu::CommandEncoder) {
        let (Some(frame), Some(motion)) = (ctx.temporal, ctx.scene.motion.as_ref()) else {
            return self.copy.encode(ctx, io, encoder);
        };
        if self.failed.load(Ordering::Acquire) {
            return self.copy.encode(ctx, io, encoder);
        }
        if ctx.warming {
            if ctx.guides.is_some() {
                self.guides.get_or_insert_with(|| Guides::new(ctx.device));
            }
            return self.copy.encode(ctx, io, encoder);
        }
        if self.size != io.output_size {
            self.release();
            let texture = ctx.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("DLSS output"),
                size: wgpu::Extent3d { width: io.output_size.0, height: io.output_size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
                view_formats: &[],
            });
            self.output = Some(texture.create_view(&Default::default()));
            self.size = io.output_size;
        }
        let result = self.output.clone().expect("output created above");
        if !self.reconstruct(ctx, io, encoder, &motion.view, &result) {
            if self.reconstructed == Some(true) {
                self.release();
            }
            self.reconstructed = Some(false);
            let views = [io.input, &ctx.scene.depth_view, &motion.view, &result];
            let mode = (self.mode, ctx.dlss_model);
            if let Err(error) = native::evaluate(ctx.device, ctx.queue, encoder, &views, frame, mode, ctx.prefix) {
                log::error!("DLSS disabled for this pass: {error}");
                self.failed.store(true, Ordering::Release);
                return self.copy.encode(ctx, io, encoder);
            }
        }
        self.copy.encode(
            ctx,
            &PassIo {
                input: &result,
                input_size: io.output_size,
                output: io.output,
                output_format: io.output_format,
                output_size: io.output_size,
            },
            encoder,
        );
    }
}

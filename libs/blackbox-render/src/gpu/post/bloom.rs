//! The bloom pass (`shaders/bloom.wgsl`): bright areas go down a chain of half-size images and back
//! up, and that light is spread over the scene without adding any.

use super::filter::{Blend, Draw, Filter, Params, bloom_wgsl};
use super::{PassContext, PassIo, PostPass};
use crate::PostSettings;
use crate::gpu::sized::SizedPair;

/// The most half-size images in the chain.
const MAX_LEVELS: usize = 6;

/// The sizes of the half-size images for a scene image of `size`: each is half the previous one
/// (at least one pixel), starting at half the scene, ending at [`MAX_LEVELS`] images or when an
/// axis gets down to four pixels.
pub(super) fn mip_sizes(size: (u32, u32)) -> Vec<(u32, u32)> {
    let mut sizes = Vec::new();
    let mut current = (size.0.max(1), size.1.max(1));
    while sizes.len() < MAX_LEVELS {
        let next = ((current.0 / 2).max(1), (current.1 / 2).max(1));
        if next == current {
            break;
        }
        sizes.push(next);
        current = next;
        if current.0.min(current.1) <= 4 {
            break;
        }
    }
    sizes
}

/// The parameter block: `a` = (strength, share of one level, exposure of the fused tone mapping, 0).
pub(super) fn params(strength: f32, levels: usize, exposure: Option<f32>) -> Params {
    Params { a: [strength, 1.0 / levels.max(1) as f32, exposure.unwrap_or(0.0), 0.0], b: [0.0; 4] }
}

struct Level {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
}

/// The half-size images, for one scene size and format.
struct Chain {
    levels: Vec<Level>,
}

impl Chain {
    fn new(device: &wgpu::Device, scene_size: (u32, u32), format: wgpu::TextureFormat) -> Self {
        let levels = mip_sizes(scene_size)
            .into_iter()
            .map(|(width, height)| {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("bloom level"),
                    size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                Level { _texture: texture, view }
            })
            .collect();
        Self { levels }
    }
}

pub(super) struct BloomPass {
    filter: Filter,
    strength: f32,
    /// The exposure of the tone mapping run as part of the composite draw, when the next pass was fused in.
    tonemap: Option<f32>,
    /// One chain per scene size and format, so a frame at each view size keeps its own.
    chain: SizedPair<((u32, u32), wgpu::TextureFormat), Chain>,
}

impl BloomPass {
    pub(super) fn new(device: &wgpu::Device, settings: &PostSettings, cache: Option<&wgpu::PipelineCache>) -> Self {
        let filter = Filter::new(device, "bloom", &bloom_wgsl()).with_pipeline_cache(cache.cloned());
        Self { filter, strength: settings.physical_bloom, tonemap: None, chain: SizedPair::new() }
    }
}

impl PostPass for BloomPass {
    fn name(&self) -> &'static str {
        "bloom"
    }

    fn set_bloom(&mut self, settings: &PostSettings) {
        self.strength = settings.physical_bloom;
    }

    fn absorb_tonemap(&mut self, exposure: Option<f32>) -> bool {
        self.tonemap = exposure;
        true
    }

    fn encode(&mut self, ctx: &PassContext<'_>, io: &PassIo<'_>, encoder: &mut wgpu::CommandEncoder) {
        let format = ctx.scene.color_format;
        let Self { filter, strength, tonemap, chain } = self;
        let chain = chain.get_or_make((io.input_size, format), || Chain::new(ctx.device, io.input_size, format));
        filter.set_params(ctx.queue, &params(*strength, chain.levels.len(), *tonemap));
        let levels = &chain.levels;
        let mut draw = |entry, src, target: &wgpu::TextureView, blend| {
            let draw = Draw { entry, src, src2: src, target, format, blend };
            filter.draw(ctx.device, encoder, &draw);
        };
        match levels.first() {
            Some(first) => draw("fs_prefilter", io.input, &first.view, Blend::Replace),
            None => return,
        }
        for pair in levels.windows(2) {
            draw("fs_down", &pair[0].view, &pair[1].view, Blend::Replace);
        }
        for pair in levels.windows(2).rev() {
            draw("fs_up", &pair[1].view, &pair[0].view, Blend::Add);
        }
        let composite = Draw {
            entry: match tonemap {
                Some(_) => "fs_composite_tonemap",
                None => "fs_composite",
            },
            src: io.input,
            src2: &levels[0].view,
            target: io.output,
            format: io.output_format,
            blend: Blend::Replace,
        };
        filter.draw(ctx.device, encoder, &composite);
    }
}

//! The copy of the finished picture to an 8-bit output, with noise in place of the bands a slow dark gradient has there
//! (docs/post-processing.md). It takes the place of the plain [`super::resolve`] copy.

use super::filter::{Blend, Draw, Filter, filter_source};
use super::{PassContext, PassIo, PostPass};
use wgpu::util::DeviceExt;

/// Even blue noise of 64 by 64 values that repeats without a seam, from `tools/bake_blue_noise.py`: a line of hex bytes per row.
const NOISE: &str = include_str!("blue_noise.txt");
const SIDE: usize = 64;
/// Where each colour starts in the noise: with the same noise in all three, a grey sky would flicker as one.
const STARTS: [[usize; 2]; 3] = [[0, 0], [37, 11], [13, 47]];

pub(in crate::gpu) const DITHER_WGSL: &str = include_str!("../../shaders/dither.wgsl");

pub(super) fn output_wgsl() -> String {
    filter_source(&[DITHER_WGSL, include_str!("../../shaders/output.wgsl")].concat())
}

pub(super) fn values() -> Vec<u8> {
    let digits: Vec<u8> = NOISE.chars().filter_map(|c| c.to_digit(16)).map(|digit| digit as u8).collect();
    digits.as_chunks().0.iter().map(|[high, low]| (high << 4) | low).collect()
}

/// The noise as a texture with one shift of it in each colour.
pub(in crate::gpu) fn noise(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    let values = values();
    let at = |i: usize, [x, y]: [usize; 2]| values[(i / SIDE + y) % SIDE * SIDE + (i % SIDE + x) % SIDE];
    let texels: Vec<u8> = (0..SIDE * SIDE)
        .flat_map(|i| {
            let [r, g, b] = STARTS.map(|start| at(i, start));
            [r, g, b, 255]
        })
        .collect();
    let desc = wgpu::TextureDescriptor {
        label: Some("dither noise"),
        size: wgpu::Extent3d { width: SIDE as u32, height: SIDE as u32, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    };
    device
        .create_texture_with_data(queue, &desc, wgpu::util::TextureDataOrder::default(), &texels)
        .create_view(&Default::default())
}

/// Whether the steps of `format` are coarse enough to show.
pub(super) fn helps(format: wgpu::TextureFormat) -> bool {
    matches!(format, wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm)
}

pub(super) struct Dither {
    filter: Filter,
    noise: Option<wgpu::TextureView>,
}

impl Dither {
    pub(super) fn new(device: &wgpu::Device, cache: Option<&wgpu::PipelineCache>) -> Self {
        let filter = Filter::new(device, "dithered output", &output_wgsl()).with_pipeline_cache(cache.cloned());
        Self { filter, noise: None }
    }
}

impl PostPass for Dither {
    fn name(&self) -> &'static str {
        "output"
    }

    fn encode(&mut self, ctx: &PassContext<'_>, io: &PassIo<'_>, encoder: &mut wgpu::CommandEncoder) {
        let noise = self.noise.get_or_insert_with(|| noise(ctx.device, ctx.queue));
        let draw = Draw {
            entry: match io.input_size == io.output_size {
                true => "fs_copy",
                false => "fs_scaled",
            },
            src: io.input,
            src2: noise,
            target: io.output,
            format: io.output_format,
            blend: Blend::Replace,
        };
        self.filter.draw(ctx.device, encoder, &draw);
    }
}

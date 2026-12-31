//! The compute passes of the bounce light.
use std::sync::OnceLock;

use super::{BLURS, cache::LightCache, images::Images};
use crate::gpu::ray_reflections::{self, Scene};
use crate::gpu::shadows::maps::Maps;
use crate::gpu::surface::targets::Targets;

const COMMON: &str = include_str!("../../shaders/bounce_common.wgsl");
const OPEN: &str = include_str!("../../shaders/bounce_open.wgsl");
const SKY: &str = include_str!("../../shaders/bounce_sky.wgsl");
const SKY_MEAN: &str = include_str!("../../shaders/bounce_sky_mean.wgsl");
const CACHE_KEY: &str = include_str!("../../shaders/light_cache_key.wgsl");
const CACHE: &str = include_str!("../../shaders/light_cache.wgsl");
const RT_LOCAL: &str = include_str!("../../shaders/rt_local_lights.wgsl");

pub(super) struct Pipelines {
    sky_mean: wgpu::ComputePipeline,
    /// The rays of a single bounce and of paths, each made when it is first used.
    traces: [OnceLock<wgpu::ComputePipeline>; 2],
    tracing: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    cache: Option<wgpu::PipelineCache>,
    settle: wgpu::ComputePipeline,
    accumulate: wgpu::ComputePipeline,
    blurs: [wgpu::ComputePipeline; BLURS],
    resolve: wgpu::ComputePipeline,
}

/// What the passes read and write.
pub(super) struct Sources<'a> {
    pub params: &'a wgpu::Buffer,
    pub surfaces: &'a Targets,
    pub motion: Option<&'a wgpu::TextureView>,
    pub images: &'a Images,
    pub shadows: &'a Maps,
    /// The light cache, or a stand-in for one.
    pub cells: &'a wgpu::Buffer,
    /// Whether the frame brings light to the cache.
    pub settles: bool,
    /// Shared linear cloud radiance/transmittance map, or a 1x1 clear-sky placeholder.
    pub sky_clouds: &'a wgpu::TextureView,
    pub sky_sampler: &'a wgpu::Sampler,
    /// Per-frame sky normalisation buffer written by `sky_mean` and read by `trace`.
    pub sky_scale: &'a wgpu::Buffer,
    /// Whether directional sky sampling on miss rays is active this frame.
    pub sky_active: bool,
}

/// One compute pass over `size` pixels in tiles of eight.
fn run(
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    pipeline: &wgpu::ComputePipeline,
    groups: &[wgpu::BindGroup],
    size: (u32, u32),
) {
    let mut pass =
        encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some(label), timestamp_writes: None });
    pass.set_pipeline(pipeline);
    for (index, group) in groups.iter().enumerate() {
        pass.set_bind_group(index as u32, group, &[]);
    }
    pass.dispatch_workgroups(size.0.div_ceil(8), size.1.div_ceil(8), 1);
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    entries: &[wgpu::BindGroupEntry<'_>],
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("bounce light"), layout, entries })
}

/// Group 0 of a pass: the parameters and its images.
fn own(
    device: &wgpu::Device,
    pipeline: &wgpu::ComputePipeline,
    params: &wgpu::Buffer,
    textures: &[wgpu::BindGroupEntry<'_>],
) -> wgpu::BindGroup {
    let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: params.as_entire_binding() }];
    entries.extend_from_slice(textures);
    bind(device, &pipeline.get_bind_group_layout(0), &entries)
}

fn texture(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) }
}

fn compute(
    device: &wgpu::Device,
    (module, entry): (&wgpu::ShaderModule, &str),
    layout: Option<&wgpu::PipelineLayout>,
    constants: &[(&str, f64)],
    cache: Option<&wgpu::PipelineCache>,
) -> wgpu::ComputePipeline {
    blackbox_gpu_passes::compile::compute(
        device,
        &wgpu::ComputePipelineDescriptor {
            label: Some(entry),
            layout,
            module,
            entry_point: Some(entry),
            compilation_options: wgpu::PipelineCompilationOptions { constants, ..Default::default() },
            cache,
        },
    )
}

impl Pipelines {
    pub fn new(device: &wgpu::Device, cache: Option<&wgpu::PipelineCache>) -> Self {
        let module = |label, source: String| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let trace = include_str!("../../shaders/bounce_trace.wgsl");
        let (enable, trace) = trace.split_once('\n').expect("directive line");
        let receiver = crate::shadow_receiver_source("2");
        let path = include_str!("../../shaders/diffuse_path.wgsl");
        let source =
            format!("{enable}\n{COMMON}\n{OPEN}\n{SKY}\n{CACHE_KEY}\n{CACHE}\n{receiver}\n{RT_LOCAL}\n{trace}\n{path}");
        let tracing = module("bounce light rays", source);
        let sky_scale = module("bounce sky scale", format!("{COMMON}\n{OPEN}\n{SKY}\n{SKY_MEAN}"));
        let denoise = include_str!("../../shaders/bounce_denoise.wgsl");
        let denoising = module("bounce light smoothing", format!("{COMMON}\n{OPEN}\n{denoise}"));
        let settle = include_str!("../../shaders/light_cache_settle.wgsl");
        let settling = module("light cache", format!("{CACHE}\n{settle}"));
        let pipeline =
            |module, entry, layout, constants: &[_]| compute(device, (module, entry), layout, constants, cache);
        let [rays, uniforms] = ray_reflections::layouts(device);
        let own = own_layout(device);
        let lamps = lamp_layout(device);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bounce light rays"),
            bind_group_layouts: &[Some(&own), Some(&rays), Some(&lamps), Some(&uniforms)],
            immediate_size: 0,
        });
        let sky_group = sky_mean_layout(device);
        let sky_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bounce sky scale"),
            bind_group_layouts: &[Some(&sky_group)],
            immediate_size: 0,
        });
        Self {
            sky_mean: pipeline(&sky_scale, "compute_sky_scale", Some(&sky_layout), &[]),
            traces: Default::default(),
            tracing,
            layout,
            cache: cache.cloned(),
            settle: pipeline(&settling, "settle", None, &[]),
            accumulate: pipeline(&denoising, "accumulate", None, &[]),
            blurs: std::array::from_fn(|i| pipeline(&denoising, "blur", None, &[("SPACING", f64::from(1 << i))])),
            resolve: pipeline(&denoising, "resolve", None, &[]),
        }
    }

    /// The rays, and what they bring to the light cache. The noisy light goes to `noisy`. `paths`: they go on from the
    /// first surface.
    pub fn trace(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        sources: &Sources<'_>,
        rt: &Scene,
        (noisy, paths): (&wgpu::TextureView, bool),
    ) {
        let Sources {
            params,
            surfaces,
            images,
            shadows,
            cells,
            settles,
            sky_clouds,
            sky_sampler,
            sky_scale,
            sky_active,
            ..
        } = *sources;
        if sky_active {
            let group = own(
                device,
                &self.sky_mean,
                params,
                &[
                    texture(6, sky_clouds),
                    wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(sky_sampler) },
                    wgpu::BindGroupEntry { binding: 8, resource: sky_scale.as_entire_binding() },
                ],
            );
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("bounce sky scale"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.sky_mean);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        let trace = self.traces[usize::from(paths)].get_or_init(|| {
            let constants = [("PATHS", f64::from(u8::from(paths)))];
            compute(device, (&self.tracing, "trace_bounce"), Some(&self.layout), &constants, self.cache.as_ref())
        });
        let [rays, uniforms] = &rt.groups;
        let groups = [
            own(
                device,
                trace,
                params,
                &[
                    texture(1, &surfaces.depth),
                    texture(2, &surfaces.normals),
                    texture(3, noisy),
                    texture(4, images.surface()),
                    wgpu::BindGroupEntry { binding: 5, resource: cells.as_entire_binding() },
                    texture(6, sky_clouds),
                    wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(sky_sampler) },
                    wgpu::BindGroupEntry { binding: 8, resource: sky_scale.as_entire_binding() },
                ],
            ),
            rays.clone(),
            bind(
                device,
                &trace.get_bind_group_layout(2),
                &[
                    wgpu::BindGroupEntry { binding: 1, resource: shadows.buffer.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&shadows.sampler) },
                    texture(8, &shadows.local),
                ],
            ),
            uniforms.clone(),
        ];
        run(encoder, "bounce light rays", trace, &groups, Images::half(images.size));
        if settles {
            let cells = [wgpu::BindGroupEntry { binding: 5, resource: cells.as_entire_binding() }];
            let group = bind(device, &self.settle.get_bind_group_layout(0), &cells);
            // `run` counts in tiles of eight.
            run(encoder, "light cache", &self.settle, &[group], (LightCache::groups() * 8, 8));
        }
    }

    /// The present filter: history and blurs, from the first working image back into it.
    pub fn filter(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, sources: &Sources<'_>) {
        let Sources { params, motion, images, .. } = *sources;
        let half = Images::half(images.size);
        let [first, second] = &images.work;
        let surface = images.surface();
        // Without motion there is no usable history either; any image does for the binding.
        let group = own(
            device,
            &self.accumulate,
            params,
            &[
                texture(1, first),
                texture(2, surface),
                texture(3, images.last_history()),
                texture(4, images.last_surface()),
                texture(5, motion.unwrap_or(surface)),
                texture(8, second),
            ],
        );
        run(encoder, "bounce light history", &self.accumulate, &[group], half);
        // The first blur's result is what the next frame builds on.
        let steps = [(second, images.history()), (images.history(), first), (first, second), (second, first)];
        for (pipeline, (from, to)) in self.blurs.iter().zip(steps) {
            let group = own(device, pipeline, params, &[texture(1, from), texture(2, surface), texture(8, to)]);
            run(encoder, "bounce light blur", pipeline, &[group], half);
        }
    }

    /// The step up from the half-size `light` to the factor at full size.
    pub fn resolve(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        sources: &Sources<'_>,
        light: &wgpu::TextureView,
    ) {
        let Sources { params, surfaces, images, .. } = *sources;
        let group = own(
            device,
            &self.resolve,
            params,
            &[
                texture(1, light),
                texture(2, images.surface()),
                texture(6, &surfaces.depth),
                texture(7, &surfaces.normals),
                texture(8, &images.output),
            ],
        );
        run(encoder, "bounce light resolve", &self.resolve, &[group], images.size);
    }
}

fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, ty, count: None }
}
const UNIFORM: wgpu::BindingType = wgpu::BindingType::Buffer {
    ty: wgpu::BufferBindingType::Uniform,
    has_dynamic_offset: false,
    min_binding_size: None,
};
fn sampled(sample_type: wgpu::TextureSampleType, view_dimension: wgpu::TextureViewDimension) -> wgpu::BindingType {
    wgpu::BindingType::Texture { sample_type, view_dimension, multisampled: false }
}

/// Group 0 of the trace: parameters, depth, normals, the two images it writes, the light cache and the sky inputs.
fn own_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let flat = wgpu::TextureViewDimension::D2;
    let stored = wgpu::BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format: wgpu::TextureFormat::Rgba16Float,
        view_dimension: flat,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("bounce light rays"),
        entries: &[
            entry(0, UNIFORM),
            entry(1, sampled(wgpu::TextureSampleType::Depth, flat)),
            entry(2, sampled(wgpu::TextureSampleType::Float { filterable: false }, flat)),
            entry(3, stored),
            entry(4, stored),
            entry(
                5,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
            entry(6, sampled(wgpu::TextureSampleType::Float { filterable: true }, flat)),
            entry(7, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            entry(
                8,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
        ],
    })
}

/// Group 0 of `compute_sky_scale`: parameters, shared cloud map, sampler and the output normalisation buffer.
fn sky_mean_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let flat = wgpu::TextureViewDimension::D2;
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("bounce sky scale"),
        entries: &[
            entry(0, UNIFORM),
            entry(6, sampled(wgpu::TextureSampleType::Float { filterable: true }, flat)),
            entry(7, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            entry(
                8,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
        ],
    })
}

/// Group 2 of the trace: the parts of the receiver group (`shadow_receiver.wgsl`) that the lamps need.
fn lamp_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("bounce light lamps"),
        entries: &[
            entry(1, UNIFORM),
            entry(3, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)),
            entry(8, sampled(wgpu::TextureSampleType::Depth, wgpu::TextureViewDimension::D2Array)),
        ],
    })
}

//! The compute passes of the bounce light.
use super::{BLURS, images::Images};
use crate::gpu::ray_reflections::{self, Scene};
use crate::gpu::shadows::maps::Maps;
use crate::gpu::surface::targets::Targets;

const COMMON: &str = include_str!("../../shaders/bounce_common.wgsl");
const OPEN: &str = include_str!("../../shaders/bounce_open.wgsl");

// Six irradiance vectors, eight distance moment pairs and a world-space address per probe.
// The shader's storage array starts after a 16-byte aligned header.
const FIELD_BYTES: u64 = 16 + 3 * 24 * 24 * 12 * 176;
const GRID: &str = include_str!("../../shaders/bounce_grid.wgsl");

struct Grid {
    field: wgpu::Buffer,
    lookup: wgpu::ComputePipeline,
}

fn tracing_source(grid: bool) -> String {
    let trace = include_str!("../../shaders/bounce_trace.wgsl");
    let (enable, trace) = trace.split_once('\n').expect("directive line");
    let receiver = crate::shadow_receiver_source("2");
    let extra = match grid {
        true => GRID,
        false => "",
    };
    format!("{enable}\n{COMMON}\n{OPEN}\n{receiver}\n{trace}\n{extra}")
}

pub(super) struct Pipelines {
    grid: Option<Grid>,
    trace: wgpu::ComputePipeline,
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
    pub refill: bool,
}

fn texture(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) }
}

impl Pipelines {
    pub fn new(device: &wgpu::Device, cache: Option<&wgpu::PipelineCache>, use_grid: bool) -> Self {
        let module = |label, source: String| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let tracing = module("bounce light rays", tracing_source(use_grid));
        let denoise = include_str!("../../shaders/bounce_denoise.wgsl");
        let denoising = module("bounce light smoothing", format!("{COMMON}\n{OPEN}\n{denoise}"));
        let pipeline = |module, entry, layout: Option<&wgpu::PipelineLayout>, constants: &[(&str, f64)]| {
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
        };
        let [rays, uniforms] = ray_reflections::layouts(device);
        let own = own_layout(device, use_grid);
        let lamps = lamp_layout(device);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bounce light rays"),
            bind_group_layouts: &[Some(&own), Some(&rays), Some(&lamps), Some(&uniforms)],
            immediate_size: 0,
        });
        let grid = use_grid.then(|| Grid {
            field: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("bounce light probe grid"),
                size: FIELD_BYTES,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            lookup: pipeline(&tracing, "read_grid", None, &[]),
        });
        let trace = match use_grid {
            true => "update_grid",
            false => "trace_bounce",
        };
        Self {
            grid,
            trace: pipeline(&tracing, trace, Some(&layout), &[]),
            accumulate: pipeline(&denoising, "accumulate", None, &[]),
            blurs: std::array::from_fn(|i| pipeline(&denoising, "blur", None, &[("SPACING", f64::from(1 << i))])),
            resolve: pipeline(&denoising, "resolve", None, &[]),
        }
    }

    pub fn cut(&self, encoder: &mut wgpu::CommandEncoder) {
        if let Some(grid) = &self.grid {
            encoder.clear_buffer(&grid.field, 0, None);
        }
    }

    pub fn encode(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, sources: &Sources<'_>, rt: &Scene) {
        let Sources { params, surfaces, motion, images, shadows, refill } = *sources;
        let mut run =
            |label, pipeline: &wgpu::ComputePipeline, groups: &[wgpu::BindGroup], dispatch: (u32, u32, u32)| {
                let mut pass = encoder
                    .begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some(label), timestamp_writes: None });
                pass.set_pipeline(pipeline);
                for (index, group) in groups.iter().enumerate() {
                    pass.set_bind_group(index as u32, group, &[]);
                }
                pass.dispatch_workgroups(dispatch.0, dispatch.1, dispatch.2);
            };
        let bind = |layout: &wgpu::BindGroupLayout, entries: &[wgpu::BindGroupEntry<'_>]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("bounce light"), layout, entries })
        };
        let own = |pipeline: &wgpu::ComputePipeline, textures: &[wgpu::BindGroupEntry<'_>]| {
            let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: params.as_entire_binding() }];
            entries.extend_from_slice(textures);
            bind(&pipeline.get_bind_group_layout(0), &entries)
        };
        let dispatch = |size: (u32, u32)| (size.0.div_ceil(8), size.1.div_ceil(8), 1);
        let [rays, uniforms] = &rt.groups;
        let half = Images::half(images.size);
        let [first, second] = &images.work;
        let surface = images.surface();
        let targets =
            [texture(1, &surfaces.depth), texture(2, &surfaces.normals), texture(3, first), texture(4, surface)];
        fn field(grid: &Grid) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry { binding: 5, resource: grid.field.as_entire_binding() }
        }
        let (input, workgroups) = match &self.grid {
            Some(grid) => (own(&self.trace, &[field(grid)]), (24, 24, if refill { 36 } else { 3 })),
            None => (own(&self.trace, &targets), dispatch(half)),
        };
        let groups = [
            input,
            rays.clone(),
            bind(
                &self.trace.get_bind_group_layout(2),
                &[
                    wgpu::BindGroupEntry { binding: 1, resource: shadows.buffer.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&shadows.sampler) },
                    texture(8, &shadows.local),
                ],
            ),
            uniforms.clone(),
        ];
        if self.grid.is_none() || rt.complete {
            run("bounce light rays", &self.trace, &groups, workgroups);
        }
        if let Some(grid) = &self.grid {
            let mut entries = targets.to_vec();
            entries.push(field(grid));
            let group = own(&grid.lookup, &entries);
            run("bounce light lookup", &grid.lookup, &[group], dispatch(half));
        }
        if self.grid.is_none() {
            // Without motion there is no usable history either; any image does for the binding.
            let group = own(
                &self.accumulate,
                &[
                    texture(1, first),
                    texture(2, surface),
                    texture(3, images.last_history()),
                    texture(4, images.last_surface()),
                    texture(5, motion.unwrap_or(surface)),
                    texture(8, second),
                ],
            );
            run("bounce light history", &self.accumulate, &[group], dispatch(half));
            // The first blur's result is what the next frame builds on.
            let steps = [(second, images.history()), (images.history(), first), (first, second), (second, first)];
            for (pipeline, (from, to)) in self.blurs.iter().zip(steps) {
                let group = own(pipeline, &[texture(1, from), texture(2, surface), texture(8, to)]);
                run("bounce light blur", pipeline, &[group], dispatch(half));
            }
        }
        let group = own(
            &self.resolve,
            &[
                texture(1, first),
                texture(2, surface),
                texture(6, &surfaces.depth),
                texture(7, &surfaces.normals),
                texture(8, &images.output),
            ],
        );
        run("bounce light resolve", &self.resolve, &[group], dispatch(images.size));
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

/// Group 0 of the trace: parameters, depth, normals, and the two images it writes.
fn own_layout(device: &wgpu::Device, grid: bool) -> wgpu::BindGroupLayout {
    if grid {
        let field = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: false },
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        return device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bounce light probe update"),
            entries: &[entry(0, UNIFORM), entry(5, field)],
        });
    }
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

#[test]
fn probe_grid_shader_and_storage_stride() {
    use naga::valid::{Capabilities, ValidationFlags, Validator};
    let text = tracing_source(true);
    let module = naga::front::wgsl::parse_str(&text).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&text)));
    Validator::new(ValidationFlags::all(), Capabilities::all()).validate(&module).unwrap();
    let probe = module.types.iter().find(|(_, ty)| ty.name.as_deref() == Some("Probe")).unwrap().1;
    let naga::TypeInner::Struct { span, .. } = probe.inner else { panic!("probe struct") };
    assert_eq!(16 + u64::from(span) * 3 * 24 * 24 * 12, FIELD_BYTES);
}

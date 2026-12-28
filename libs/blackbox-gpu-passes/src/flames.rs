//! Bounded volumetric flames. The jets' WGSL ports mattatz/THREE.Fire (MIT); the fireball is this project's own.
mod backdrop;
mod fireball;
mod gather;
mod turbulence;
use std::collections::HashMap;

use blackbox_gfx::{FlameVolume, TextureHandle};
use wgpu::util::DeviceExt;

use crate::{SoftDraw, WorldBindings, world::write_mask};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Instance {
    to_world: [[f32; 4]; 4],
    from_world: [[f32; 4]; 4],
    parameters: [f32; 4],
    root: [f32; 4],
    tail: [f32; 4],
    shape: [f32; 4],
    root_color: [f32; 4],
    tail_color: [f32; 4],
    contact_plane: [f32; 4],
}

/// Colour with its own light, over what it covers.
const OVER: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
    // Source alpha carries extinction, not scene coverage.
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
};

pub struct Flames {
    shader: wgpu::ShaderModule,
    gather: gather::Gather,
    turbulence: turbulence::Turbulence,
    layout: wgpu::PipelineLayout,
    depth_layout: wgpu::BindGroupLayout,
    buffer: wgpu::Buffer,
    capacity: usize,
    /// The lookup of each uploaded volume, and whether it is a fireball.
    textures: Vec<(TextureHandle, bool)>,
    backdrop: backdrop::Backdrop,
    /// Time and raggedness of the fireballs' heat haze.
    haze: [f32; 2],
    pipelines: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    format: wgpu::TextureFormat,
    cache: Option<wgpu::PipelineCache>,
}

impl Flames {
    pub fn new(device: &wgpu::Device, bindings: &WorldBindings, cache: Option<&wgpu::PipelineCache>) -> Self {
        let depth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("flame scene depth"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("volumetric flames"),
            bind_group_layouts: &[Some(&bindings.globals_layout), Some(&bindings.texture_layout), Some(&depth_layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("THREE.Fire WGSL port"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(include_str!("shaders/flame_noise.wgsl"), include_str!("shaders/flames.wgsl")).into(),
            ),
        });
        let fireball = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fireball"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/fireball.wgsl").into()),
        });
        let add = pipeline(device, &layout, &fireball, "fs_main", gather::Gather::target(), cache);
        Self {
            shader,
            gather: gather::Gather::new(device, &bindings.globals_layout, &depth_layout, add),
            turbulence: turbulence::Turbulence::new(device),
            layout,
            depth_layout,
            buffer: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("flame volumes"),
                contents: bytemuck::bytes_of(&Instance::zero()),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            }),
            capacity: 1,
            textures: Vec::new(),
            backdrop: Default::default(),
            haze: [0.0; 2],
            pipelines: HashMap::new(),
            format: crate::HDR_FORMAT,
            cache: cache.cloned(),
        }
    }

    pub fn use_format(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        self.format = format;
        self.gather.use_format(device, format, self.cache.as_ref());
        self.pipelines.entry(format).or_insert_with(|| {
            let entry = match crate::world::is_srgb(format) {
                true => "fs_main_srgb",
                false => "fs_main",
            };
            let target = wgpu::ColorTargetState { format, blend: Some(OVER), write_mask: write_mask(format) };
            pipeline(device, &self.layout, &self.shader, entry, target, self.cache.as_ref())
        });
    }

    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, volumes: &[FlameVolume]) {
        self.turbulence.prepare(device, queue);
        self.textures.clear();
        self.backdrop.boxes.clear();
        let mut instances = Vec::with_capacity(volumes.len());
        for v in volumes.iter().take(64) {
            let a = &v.appearance;
            if !v.to_world.is_finite()
                || v.to_world.determinant().abs() < 1e-8
                || !v.time.is_finite()
                || !v.seed.is_finite()
                || !v.intensity.is_finite()
                || v.intensity <= 0.0
                || !a.root_tint.is_finite()
                || !a.tail_tint.is_finite()
                || !a.bend.is_finite()
                || !a.contact_plane.is_finite()
                || !a.density.is_finite()
                || !a.turbulence.is_finite()
                || !a.hot_core.is_finite()
                || a.billow.is_some_and(|gas| !gas.phase.is_finite())
                || a.fireball.as_ref().is_some_and(|ball| !fireball::finite(ball))
                || !a.radial_scale.is_finite()
                || a.root_color.iter().chain(a.tail_color.iter()).any(|c| !c.is_finite())
            {
                continue;
            }
            self.textures.push((v.texture, a.fireball.is_some()));
            self.backdrop.boxes.push(v.to_world);
            if let Some(ball) = &a.fireball {
                if !self.textures[..self.textures.len() - 1].iter().any(|(_, fireball)| *fireball) {
                    self.haze = [v.time, a.turbulence];
                }
                instances.push(fireball::instance(v, ball));
                continue;
            }
            instances.push(Instance {
                to_world: v.to_world.to_cols_array_2d(),
                from_world: v.to_world.inverse().to_cols_array_2d(),
                parameters: [
                    v.time,
                    v.seed,
                    // The shader distinguishes warm flashes (0), jets (1) and rolling gas (2..3).
                    a.billow.map_or(f32::from(v.blue), |gas| 2.0 + gas.phase.clamp(0.0, 1.0)),
                    v.intensity.clamp(0.0, 16.0) * v.to_world.determinant().signum(),
                ],
                root: a.root_tint.max(glam::Vec3::ZERO).extend(a.density.clamp(0.0, 4.0)).to_array(),
                tail: a.tail_tint.max(glam::Vec3::ZERO).extend(a.turbulence.clamp(0.0, 2.0)).to_array(),
                shape: [a.bend.x, a.bend.z, a.radial_scale.clamp(1.0, 16.0), a.hot_core.clamp(0.0, 1.0)],
                root_color: a.root_color,
                tail_color: a.tail_color,
                contact_plane: a.contact_plane.to_array(),
            });
        }
        if instances.is_empty() {
            return;
        }
        if instances.len() > self.capacity {
            self.capacity = instances.len().next_power_of_two();
            self.buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("flame volumes"),
                size: (self.capacity * std::mem::size_of::<Instance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&instances));
    }

    pub fn draw<'t>(
        &mut self,
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        draw: &SoftDraw<'_>,
        texture: impl Fn(TextureHandle) -> Option<&'t wgpu::BindGroup>,
    ) {
        if self.textures.is_empty() {
            return;
        }
        let Some(turbulence) = self.turbulence.view() else { return };
        // Each view owns its inverse: a later mirror must not overwrite it before submission.
        let target = draw.target.texture();
        let view_proj = draw.inverse_view_proj.inverse();
        let gathered = self.gathered(view_proj, target.size());
        let (scene, bounds) = self.backdrop.capture(device, encoder, target, view_proj);
        let mut params = [0.0_f32; 28];
        params[..16].copy_from_slice(&draw.inverse_view_proj.to_cols_array());
        params[16..20].copy_from_slice(&bounds.map(|n| n as f32));
        if let Some(region) = gathered {
            params[20..24].copy_from_slice(&region.map(|n| n as f32));
        }
        params[24..].copy_from_slice(&[target.width() as f32, target.height() as f32, self.haze[0], self.haze[1]]);
        let inverse = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("flame view inverse"),
            contents: bytemuck::cast_slice(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let depth = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("flame scene depth"),
            layout: &self.depth_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(draw.depth) },
                wgpu::BindGroupEntry { binding: 1, resource: inverse.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(scene) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(turbulence) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.turbulence.sampler) },
            ],
        });
        let volumes = |fireball: bool| {
            let kind = move |(_, (_, is)): &(usize, &(TextureHandle, bool))| *is == fireball;
            self.textures.iter().enumerate().filter(kind)
        };
        if let Some(region) = gathered {
            let mut pass = self.gather.begin(device, encoder, region);
            pass.set_pipeline(&self.gather.add);
            pass.set_bind_group(0, draw.globals, &[]);
            pass.set_bind_group(2, &depth, &[]);
            pass.set_vertex_buffer(0, self.buffer.slice(..));
            for (i, (handle, _)) in volumes(true) {
                let Some(binding) = texture(*handle) else { continue };
                pass.set_bind_group(1, binding, &[]);
                pass.draw(0..36, i as u32..i as u32 + 1);
            }
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("volumetric flames"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: draw.target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_bind_group(0, draw.globals, &[]);
        pass.set_bind_group(2, &depth, &[]);
        pass.set_pipeline(&self.pipelines[&self.format]);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        for (i, (handle, _)) in volumes(false) {
            let Some(binding) = texture(*handle) else { continue };
            pass.set_bind_group(1, binding, &[]);
            pass.draw(0..36, i as u32..i as u32 + 1);
        }
        if let Some(region) = gathered {
            self.gather.end(&mut pass, self.format, region);
        }
    }

    /// The part of the view that the fireballs cover.
    fn gathered(&self, view_proj: glam::Mat4, size: wgpu::Extent3d) -> Option<[u32; 4]> {
        let fires = self.backdrop.boxes.iter().zip(&self.textures).filter(|(_, (_, fireball))| *fireball);
        let boxes: Vec<_> = fires.map(|(model, _)| *model).collect();
        backdrop::cover(&boxes, view_proj, size.width, size.height)
    }
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    fragment: &str,
    target: wgpu::ColorTargetState,
    cache: Option<&wgpu::PipelineCache>,
) -> wgpu::RenderPipeline {
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4,
        4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4,
        9 => Float32x4, 10 => Float32x4, 11 => Float32x4, 12 => Float32x4, 13 => Float32x4,
        14 => Float32x4
    ];
    crate::compile::render(
        device,
        &wgpu::RenderPipelineDescriptor {
            label: Some("volumetric flames"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            // The shader selects exit faces, including reflected source marker frames.
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(fragment),
                compilation_options: Default::default(),
                targets: &[Some(target)],
            }),
            multiview_mask: None,
            cache,
        },
    )
}

impl Instance {
    fn zero() -> Self {
        bytemuck::Zeroable::zeroed()
    }
}

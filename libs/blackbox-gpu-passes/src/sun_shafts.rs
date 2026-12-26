//! Shafts of sunlight in the air: a half-resolution march through the sun's shadow maps, smoothed over a fraction of
//! a second and added to the finished scene; see `docs/sun-shafts.md`.
use std::{collections::HashMap, time::Instant};

use glam::Mat4;

use crate::{LocalFogShadows, SoftDraw, WorldBindings, world::write_mask};

/// Lit and shaded air, or the light and shade they turn into, around the scene distance.
const IMAGE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Views (depth images) whose buffers are kept: the main view and a few captures.
const KEPT_VIEWS: usize = 3;

/// Seconds over which a shaft fades in and out. Leaves close to a fast camera would make the shafts flicker otherwise.
const FADE: f32 = 0.15;
/// Longest gap between two frames, in seconds, that the shafts carry over.
const LONGEST_GAP: f32 = 0.25;

/// How strongly the air shows the sun this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SunShafts {
    /// The player's strength; zero draws nothing.
    pub strength: f32,
    /// Share of the sun the overcast lets through, 0 to 1.
    pub clear: f32,
}

impl SunShafts {
    /// Whether anything would be drawn.
    fn visible(self) -> bool {
        self.strength.min(self.clear) > 0.0
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    inverse: [[f32; 4]; 4],
    previous: [[f32; 4]; 4],
    tuning: [f32; 4],
}

type Inputs = [wgpu::TextureView; 4];

struct View {
    params: wgpu::Buffer,
    /// What `group` was built from: depth, cascades, detail cascades and clouds, and the shadow block.
    inputs: (Inputs, wgpu::Buffer),
    group: wgpu::BindGroup,
    images: Images,
    /// When this view was last drawn, and its view projection then.
    last: Option<(Instant, Mat4)>,
}

/// The half-resolution images of a view and the pairs of them its passes read.
struct Images {
    marched: wgpu::TextureView,
    /// The air of this frame and of the one before, taking turns.
    air: [wgpu::TextureView; 2],
    light: wgpu::TextureView,
    /// The marched image with the air it is blended into: that of the other turn.
    blend: [wgpu::BindGroup; 2],
    /// The air of each turn.
    shade: [wgpu::BindGroup; 2],
    result: wgpu::BindGroup,
    turn: usize,
}

pub struct Shafts {
    shader: wgpu::ShaderModule,
    input_layout: wgpu::BindGroupLayout,
    image_layout: wgpu::BindGroupLayout,
    layout: wgpu::PipelineLayout,
    /// The march, the smoothing and the lighting, built when the shafts are first drawn.
    passes: Option<[wgpu::RenderPipeline; 3]>,
    composite: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    format: wgpu::TextureFormat,
    cache: Option<wgpu::PipelineCache>,
    /// The most recently drawn last.
    views: Vec<View>,
    /// Mist or rain in the air, 0 to 1.
    pub(crate) mist: f32,
}

impl Shafts {
    pub fn new(device: &wgpu::Device, bindings: &WorldBindings, cache: Option<&wgpu::PipelineCache>) -> Self {
        let array = wgpu::TextureViewDimension::D2Array;
        let input_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sun shaft inputs"),
            entries: &[
                texture_entry(0, wgpu::TextureSampleType::Depth, wgpu::TextureViewDimension::D2),
                entry(1, UNIFORM),
                entry(2, UNIFORM),
                texture_entry(3, wgpu::TextureSampleType::Depth, array),
                texture_entry(4, wgpu::TextureSampleType::Depth, array),
                texture_entry(5, UNFILTERED, wgpu::TextureViewDimension::D2),
                entry(6, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)),
            ],
        });
        let image_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sun shaft image"),
            entries: &[0, 1].map(|binding| texture_entry(binding, UNFILTERED, wgpu::TextureViewDimension::D2)),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sun shafts"),
            bind_group_layouts: &[Some(&bindings.globals_layout), Some(&input_layout), Some(&image_layout)],
            immediate_size: 0,
        });
        Self {
            shader: device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("sun shafts"),
                source: wgpu::ShaderSource::Wgsl(include_str!("shaders/sun_shafts.wgsl").into()),
            }),
            input_layout,
            image_layout,
            layout,
            passes: None,
            composite: HashMap::new(),
            format: crate::HDR_FORMAT,
            cache: cache.cloned(),
            views: Vec::new(),
            mist: 0.0,
        }
    }

    pub fn use_format(&mut self, format: wgpu::TextureFormat) {
        self.format = format;
    }

    /// Add the shafts to `draw.target`. Draws nothing without the sun's shadow maps, and drops the images while the
    /// shafts are off.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        draw: &SoftDraw<'_>,
        shafts: SunShafts,
    ) {
        if shafts.strength <= 0.0 {
            self.views.clear();
        }
        let Some(shadows) = draw.local_fog_shadows.as_ref().filter(|_| shafts.visible()) else { return };
        self.prepare_pipelines(device);
        self.prepare_view(device, draw.depth, shadows);
        let (Some([march, smooth, light]), Some(composite), Some(view)) =
            (&self.passes, self.composite.get(&self.format), self.views.last_mut())
        else {
            return;
        };
        let now = Instant::now();
        let world_to_clip = draw.inverse_view_proj.inverse();
        let last = view.last.replace((now, world_to_clip)).filter(|_| !draw.camera_cut);
        let gap = last.map_or(f32::INFINITY, |(then, _)| now.duration_since(then).as_secs_f32());
        let keep = match gap <= LONGEST_GAP {
            true => (-gap / FADE).exp(),
            false => 0.0,
        };
        let params = Params {
            inverse: draw.inverse_view_proj.to_cols_array_2d(),
            previous: last.map_or(world_to_clip, |(_, previous)| previous).to_cols_array_2d(),
            tuning: [shafts.strength, shafts.clear.clamp(0.0, 1.0), self.mist.clamp(0.0, 1.0), keep],
        };
        queue.write_buffer(&view.params, 0, bytemuck::bytes_of(&params));
        let images = &mut view.images;
        images.turn = 1 - images.turn;
        let turn = images.turn;
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        // The march reads no image; the pipelines share one layout, so it gets one it does not write.
        let steps = [
            ("march sun shafts", march, &images.result, &images.marched, clear),
            ("smooth sun shafts", smooth, &images.blend[turn], &images.air[turn], clear),
            ("light sun shafts", light, &images.shade[turn], &images.light, clear),
            ("composite sun shafts", composite, &images.result, draw.target, wgpu::LoadOp::Load),
        ];
        for (label, pipeline, image, target, load) in steps {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, draw.globals, &[]);
            pass.set_bind_group(1, &view.group, &[]);
            pass.set_bind_group(2, image, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn prepare_pipelines(&mut self, device: &wgpu::Device) {
        if self.passes.is_none() {
            let build = |entry| self.pipeline(device, IMAGE_FORMAT, entry, None);
            self.passes = Some([build("fs_march"), build("fs_smooth"), build("fs_light")]);
        }
        if self.composite.contains_key(&self.format) {
            return;
        }
        let entry = match crate::world::is_srgb(self.format) {
            true => "fs_composite_srgb",
            false => "fs_composite",
        };
        let composite = self.pipeline(device, self.format, entry, Some(LIGHT_AND_SHADE));
        self.composite.insert(self.format, composite);
    }

    fn pipeline(
        &self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        entry: &str,
        blend: Option<wgpu::BlendState>,
    ) -> wgpu::RenderPipeline {
        crate::compile::render(
            device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("sun shafts"),
                layout: Some(&self.layout),
                vertex: wgpu::VertexState {
                    module: &self.shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &self.shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: write_mask(format) })],
                }),
                multiview_mask: None,
                cache: self.cache.as_ref(),
            },
        )
    }

    /// Put the view that draws against `depth` last, building what its inputs changed.
    fn prepare_view(&mut self, device: &wgpu::Device, depth: &wgpu::TextureView, shadows: &LocalFogShadows<'_>) {
        let inputs = (
            [depth.clone(), shadows.cascades.clone(), shadows.detail.clone(), shadows.cloud.clone()],
            shadows.data.clone(),
        );
        let known = self.views.iter().position(|view| view.inputs.0[0] == *depth);
        if let Some(index) = known {
            let mut view = self.views.remove(index);
            if view.inputs != inputs {
                view.group = self.input_group(device, &view.params, &inputs, shadows.sampler);
                view.inputs = inputs;
            }
            self.views.push(view);
            return;
        }
        if self.views.len() == KEPT_VIEWS {
            self.views.remove(0);
        }
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sun shaft parameters"),
            size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let size = depth.texture().size();
        let images = self.images(device, size.width.div_ceil(2), size.height.div_ceil(2));
        let group = self.input_group(device, &params, &inputs, shadows.sampler);
        self.views.push(View { params, inputs, group, images, last: None });
    }

    fn input_group(
        &self,
        device: &wgpu::Device,
        params: &wgpu::Buffer,
        ([depth, cascades, detail, cloud], data): &(Inputs, wgpu::Buffer),
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        let resources = [
            wgpu::BindingResource::TextureView(depth),
            params.as_entire_binding(),
            data.as_entire_binding(),
            wgpu::BindingResource::TextureView(cascades),
            wgpu::BindingResource::TextureView(detail),
            wgpu::BindingResource::TextureView(cloud),
            wgpu::BindingResource::Sampler(sampler),
        ];
        let mut binding = 0..;
        let entries = resources.map(|resource| wgpu::BindGroupEntry { binding: binding.next().unwrap_or(0), resource });
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sun shaft inputs"),
            layout: &self.input_layout,
            entries: &entries,
        })
    }

    fn images(&self, device: &wgpu::Device, width: u32, height: u32) -> Images {
        let image = || {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("sun shafts half resolution"),
                size: wgpu::Extent3d { width: width.max(1), height: height.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: IMAGE_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            texture.create_view(&Default::default())
        };
        let group = |image, before| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sun shaft image"),
                layout: &self.image_layout,
                entries: &[(0, image), (1, before)].map(|(binding, view)| wgpu::BindGroupEntry {
                    binding,
                    resource: wgpu::BindingResource::TextureView(view),
                }),
            })
        };
        let (marched, air, light) = (image(), [image(), image()], image());
        Images {
            blend: [group(&marched, &air[1]), group(&marched, &air[0])],
            shade: [group(&air[0], &air[0]), group(&air[1], &air[1])],
            result: group(&light, &light),
            marched,
            air,
            light,
            turn: 0,
        }
    }
}

const UNFILTERED: wgpu::TextureSampleType = wgpu::TextureSampleType::Float { filterable: false };
const UNIFORM: wgpu::BindingType = wgpu::BindingType::Buffer {
    ty: wgpu::BufferBindingType::Uniform,
    has_dynamic_offset: false,
    min_binding_size: None,
};
/// Adds the light to the share of the scene that is kept, and leaves the scene's alpha alone.
const LIGHT_AND_SHADE: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::SrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
};

fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None }
}

fn texture_entry(
    binding: u32,
    sample_type: wgpu::TextureSampleType,
    view_dimension: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayoutEntry {
    entry(binding, wgpu::BindingType::Texture { sample_type, view_dimension, multisampled: false })
}

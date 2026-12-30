//! Velocity motion blur: every pixel is smeared along its own movement on screen, from the motion vectors.
//!
//! It runs on the scene's linear light, right after the temporal upscaler and before exposure, bloom and tone mapping, so
//! a lamp leaves a bright streak and the bloom sees it. The scene asks for it with [`blackbox_gfx::MotionBlur`]; a frame
//! without motion vectors (a capture, the mirror, the first frame after a cut) is left out of the plan by the chain.
//! See `docs/motion-blur.md`.

mod emitters;
mod images;
#[cfg(test)]
mod tests;

use blackbox_gfx::MotionBlur;
use glam::{DMat4, DVec4, Mat4, Vec3};

use super::{PassContext, PassIo, PostChain, PostPass};
use crate::gpu::temporal::TemporalFrame;
use images::Images;

pub(super) const NAME: &str = "motion blur";
/// The format of the half-size images: signed movement in pixels and a distance, or light and its share.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Movement below this many pixels (of a 1080-line half-size image) in one exposure stays sharp: the camera's shake and
/// what lies near the vanishing point.
const STILL: f32 = 1.0;
/// The longest streak, as a share of the picture's height. A tile of the shader holds half of it.
const LONGEST: f32 = 0.055;
/// Under frame generation a streak never covers more than this share of the way between two drawn frames: the picture in
/// between brings its own copy of it.
const GENERATED: f32 = 0.5;

/// The uniform block of `motion_blur.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    current: [f32; 16],
    previous: [f32; 16],
    turned: [f32; 16],
    with_car: [f32; 16],
    in_car: [f32; 16],
    car: [f32; 4],
    shape: [f32; 4],
    lens: [f32; 4],
}

/// The stages in the order they run, each with its fragment entry point.
const STAGES: [&str; 5] = ["fs_velocity", "fs_tile_eight", "fs_tile_four", "fs_neighbour", "fs_gather"];

pub(super) struct Pass {
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    shader: wgpu::ShaderModule,
    stages: [wgpu::RenderPipeline; STAGES.len()],
    emitters: emitters::Emitters,
    /// The last stage writes the chain's image: one per format it was asked for.
    composite: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    sampler: wgpu::Sampler,
    uniforms: wgpu::Buffer,
    images: Option<Images>,
    wish: MotionBlur,
    /// Where the player's car stood on the last blurred frame.
    car: Option<Mat4>,
    cache: Option<wgpu::PipelineCache>,
}

fn pipeline(
    device: &wgpu::Device,
    (layout, shader): (&wgpu::PipelineLayout, &wgpu::ShaderModule),
    (entry, format): (&'static str, wgpu::TextureFormat),
    cache: Option<&wgpu::PipelineCache>,
) -> wgpu::RenderPipeline {
    blackbox_gpu_passes::compile::render(
        device,
        &wgpu::RenderPipelineDescriptor {
            label: Some(entry),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache,
        },
    )
}

impl Pass {
    pub(super) fn new(device: &wgpu::Device, cache: Option<&wgpu::PipelineCache>) -> Self {
        let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let light = wgpu::TextureSampleType::Float { filterable: true };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(NAME),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture(2, light),
                texture(3, light),
                texture(4, light),
                texture(5, wgpu::TextureSampleType::Depth),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(NAME),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(NAME),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../shaders/motion_blur.wgsl").into()),
        });
        let stages = STAGES.map(|entry| pipeline(device, (&pipeline_layout, &shader), (entry, FORMAT), cache));
        // The usual next pass reads the HDR image, so its pipeline is there before the first drive.
        let hdr = crate::gpu::targets::HDR_FORMAT;
        let composite = vec![(hdr, pipeline(device, (&pipeline_layout, &shader), ("fs_composite", hdr), cache))];
        Self {
            emitters: emitters::Emitters::new(device, &pipeline_layout, &shader, cache),
            stages,
            composite,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some(NAME),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            uniforms: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(NAME),
                size: size_of::<Uniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            layout,
            pipeline_layout,
            shader,
            images: None,
            wish: MotionBlur::default(),
            car: None,
            cache: cache.cloned(),
        }
    }

    pub(super) fn set(&mut self, wish: MotionBlur) {
        self.wish = wish;
    }

    /// The share of the way between two frames the shutter is open for, or `None` when `frame` is not to be blurred.
    pub(super) fn shutter(&self, frame: Option<&TemporalFrame>, generated: bool) -> Option<f32> {
        let share = self.wish.exposure / self.wish.frame_time;
        let blurs = frame.is_some_and(|frame| !frame.reset) && share.is_finite() && share > 0.0;
        blurs.then_some(match generated {
            true => share.min(GENERATED),
            false => share,
        })
    }

    /// The pass for this frame's chain, or `None` for a frame it leaves alone.
    pub(super) fn joins(&mut self, ctx: &PassContext<'_>) -> Option<&mut dyn PostPass> {
        let motion = ctx.motion.filter(|_| ctx.scene.motion.is_some() && !ctx.secondary_view);
        if self.shutter(motion, ctx.frame_generation).is_some() {
            return Some(self);
        }
        if motion.is_some() {
            // The car's last place is too old for the next frame.
            self.car = self.wish.car.map(|car| car.to_world);
        }
        None
    }
}

impl PostChain {
    /// Bring the velocity motion blur in or out and tell it what this frame asks for. Returns whether it came or went:
    /// the scene then needs other targets.
    pub(in crate::gpu) fn set_motion_blur(&mut self, device: &wgpu::Device, wish: Option<MotionBlur>) -> bool {
        let had = self.motion_blur.is_some();
        match wish {
            Some(wish) => {
                self.motion_blur.get_or_insert_with(|| Box::new(Pass::new(device, self.cache.as_ref()))).set(wish)
            }
            None => self.motion_blur = None,
        }
        had != self.motion_blur.is_some()
    }

    pub(in crate::gpu) fn set_blur_emitters(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layer: &blackbox_gfx::EffectLayer,
    ) {
        if let Some(blur) = &mut self.motion_blur {
            blur.emitters.upload(device, queue, layer, blur.wish.car);
        }
    }

    /// Whether the scene needs motion vectors for the velocity motion blur.
    pub(in crate::gpu) fn has_motion_blur(&self) -> bool {
        self.motion_blur.is_some()
    }
}

fn wide(matrix: Mat4) -> DMat4 {
    DMat4::from_cols_array(&matrix.to_cols_array().map(f64::from))
}

fn narrow(matrix: DMat4) -> [f32; 16] {
    matrix.to_cols_array().map(|value| value as f32)
}

/// The block for one frame. The matrices are joined in double precision: the city is kilometres wide.
fn uniforms(
    wish: &MotionBlur,
    before: Option<Mat4>,
    frame: &TemporalFrame,
    shutter: f32,
    half_height: f32,
) -> Uniforms {
    let to_world = wide(frame.unjittered).inverse();
    let previous = wide(frame.previous);
    // Depth zero is a direction; without its place it only turns.
    let direction = DMat4::from_diagonal(DVec4::new(1.0, 1.0, 1.0, 0.0));
    let car = wish.car.map(|car| {
        let now = wide(car.to_world);
        (now.inverse(), wide(before.unwrap_or(car.to_world)), car.half)
    });
    let (in_car, with_car, half) = match car {
        Some((inverse, before, half)) => {
            let in_car = inverse * to_world;
            (narrow(in_car), narrow(previous * before * in_car), half.extend(1.0))
        }
        None => (narrow(DMat4::IDENTITY), narrow(DMat4::IDENTITY), Vec3::ZERO.extend(0.0)),
    };
    Uniforms {
        current: frame.unjittered.to_cols_array(),
        previous: frame.previous.to_cols_array(),
        turned: narrow(previous * direction * to_world),
        with_car,
        in_car,
        car: half.to_array(),
        shape: [shutter, wish.camera_turns, STILL * half_height / 1080.0, LONGEST * half_height],
        lens: [frame.near, 0.0, 0.0, 0.0],
    }
}

impl PostPass for Pass {
    fn name(&self) -> &'static str {
        NAME
    }

    fn encode(&mut self, ctx: &PassContext<'_>, io: &PassIo<'_>, encoder: &mut wgpu::CommandEncoder) {
        let (Some(frame), Some(motion)) = (ctx.motion, ctx.scene.motion.as_ref()) else { return };
        let shutter = self.shutter(Some(frame), ctx.frame_generation).unwrap_or(0.0);
        if self.images.as_ref().is_none_or(|images| !images.fits(io.input_size)) {
            self.images = Some(Images::new(ctx.device, io.input_size));
        }
        let images = self.images.as_mut().expect("made above");
        let (width, height) = (images.half.0 as f32, images.half.1 as f32);
        let mut block = uniforms(&self.wish, self.car, frame, shutter, height);
        block.lens = [frame.near, height / (0.5 * frame.fov_y).tan(), width, height];
        self.car = self.wish.car.map(|car| car.to_world);
        ctx.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&block));
        let shared = images::Shared { layout: &self.layout, sampler: &self.sampler, uniforms: &self.uniforms };
        let groups = images.groups(ctx.device, &shared, [io.input, &motion.view, &motion.depth]);
        let format = io.output_format;
        if !self.composite.iter().any(|(made, _)| *made == format) {
            let parts = (&self.pipeline_layout, &self.shader);
            let made = pipeline(ctx.device, parts, ("fs_composite", format), self.cache.as_ref());
            self.composite.push((format, made));
        }
        let last = self.composite.iter().find(|(made, _)| *made == format).map(|(_, made)| made);
        let pipelines = self.stages.iter().chain(last);
        let targets = images.targets().into_iter().chain([io.output]);
        for (stage, ((pipeline, target), group)) in pipelines.zip(targets).zip(groups).enumerate() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(NAME),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
            if stage == 0 {
                self.emitters.draw(&mut pass);
            }
        }
    }
}

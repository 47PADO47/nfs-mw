//! Falling rain, drop by drop (`docs/rain.md`): thin streaks near and far, patches of many beyond them, and splashes on the
//! road. Everything is placed by the vertex shader from a number, so a frame uploads one small block.
//!
//! It is drawn over the finished, upscaled picture: drops have no motion vectors, and an upscaler would smear them.
use std::collections::HashMap;

use blackbox_gfx::{FogShelter, LocalLight, RAIN_GROUPS, Rainfall};
use glam::{DVec3, Mat4, Vec2, Vec3, Vec4};

use crate::bind_cache::BindCache;
use crate::world::{is_srgb, write_mask};

const LIGHTS: usize = 24;
const ROOFS: usize = 16;
/// Views of one frame that each need a block of their own.
const VIEWS: usize = 4;
/// Splashes on the road in the heaviest rain.
const SPLASHES: u32 = 6000;
/// Metres after which the splashes repeat, as in the shader.
const SPLASH_SIDE: f64 = 34.0;
/// Metres after which the gusts repeat, as in the shader.
const GUST_PERIOD: f64 = 512.0;
/// Seconds after which the splashes start over.
const CLOCK: f64 = 2048.0;
/// Metres from the camera within which roofs count.
const REACH: f32 = 110.0;

struct Layer {
    /// Drops in the heaviest rain.
    drops: u32,
    /// Sides of the box they are seen in, metres.
    size: Vec3,
    /// How fast it fills with the rain: a low power has most of its drops in light rain already.
    fill: f32,
}

/// The last one's drops are patches of many.
const LAYERS: [Layer; 4] = [
    Layer { drops: 2600, size: Vec3::new(17.0, 17.0, 11.0), fill: 1.1 },
    Layer { drops: 15_000, size: Vec3::new(44.0, 44.0, 22.0), fill: 0.9 },
    Layer { drops: 26_000, size: Vec3::new(104.0, 104.0, 40.0), fill: 0.7 },
    Layer { drops: 5000, size: Vec3::new(190.0, 190.0, 52.0), fill: 0.6 },
];

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GpuLight {
    place: Vec4,
    direction: Vec4,
    colour: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GpuRoof {
    bounds: Vec4,
    info: Vec4,
    points: [Vec4; 8],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Block {
    clip: Mat4,
    place: Mat4,
    ahead: Vec4,
    screen: Vec4,
    weather: Vec4,
    light: Vec4,
    splash: Vec4,
    air: Vec4,
    haze: Vec4,
    speed: [Vec4; RAIN_GROUPS],
    layers: [Vec4; LAYERS.len()],
    origin: [Vec4; RAIN_GROUPS * LAYERS.len()],
    lights: [GpuLight; LIGHTS],
    roofs: [GpuRoof; ROOFS],
}

/// The camera one picture is drawn with.
#[derive(Debug, Clone, Copy)]
pub struct RainView {
    /// World to clip space without an upscaler's jitter.
    pub view_proj: Mat4,
    pub camera: Vec3,
    pub fov_y: f32,
    pub near: f32,
    /// Pixels of the picture it is drawn into.
    pub size: (u32, u32),
}

/// The part of `value` past the last whole one, for each axis. In double precision: the world is large.
fn part(value: DVec3) -> Vec3 {
    (value - value.floor()).as_vec3()
}

/// How many drops of each layer fall in rain of `amount`.
fn counts(amount: f32) -> [u32; LAYERS.len()] {
    LAYERS.each_ref().map(|layer| (layer.drops as f32 * amount.clamp(0.0, 1.0).powf(layer.fill)) as u32)
}

/// How even distant rain is, 0 to 1. By day and up to town speeds single patches would stand out before dark walls.
fn evenness(night: f32, speed: f32) -> f32 {
    let day = ((0.95 - night) / 0.35).clamp(0.0, 1.0);
    let slow = ((48.0 - speed) / 22.0).clamp(0.0, 1.0);
    day * slow
}

fn block(rain: &Rainfall, view: &RainView, lights: &[LocalLight], roofs: &[FogShelter]) -> Block {
    let camera = view.camera.as_dvec3();
    let clip = view.view_proj * Mat4::from_translation(view.camera);
    let place = clip.inverse();
    let middle = place * Vec4::new(0.0, 0.0, 0.5, 1.0);
    let ahead = (middle.truncate() / middle.w).truncate().normalize_or(Vec2::X);
    let size = Vec2::new(view.size.0 as f32, view.size.1 as f32);
    let mut out = <Block as bytemuck::Zeroable>::zeroed();
    out.clip = clip;
    out.place = place;
    out.ahead = ahead.extend(rain.ground - view.camera.z).extend(0.0);
    out.screen = size.extend(size.y * 0.5 / (view.fov_y * 0.5).tan()).extend(view.near);
    out.weather = Vec4::new(rain.amount, rain.night, rain.seconds.rem_euclid(CLOCK) as f32, rain.amount);
    out.splash = part(-camera / SPLASH_SIDE).truncate().extend(0.0).extend(0.0);
    let air = part((camera - rain.gusts) / GUST_PERIOD) * GUST_PERIOD as f32;
    out.air = air.truncate().extend(rain.camera_velocity.length()).extend(0.0);
    out.haze = rain.haze.extend(evenness(rain.night, rain.camera_velocity.length()));
    for (speed, velocity) in out.speed.iter_mut().zip(rain.velocities) {
        *speed = (velocity - rain.camera_velocity).extend(-velocity.z);
    }
    let mut first = 0;
    for (index, (layer, count)) in LAYERS.iter().zip(counts(rain.amount)).enumerate() {
        out.layers[index] = layer.size.extend(first as f32);
        first += count;
        for (group, moved) in rain.moved.iter().enumerate() {
            out.origin[index * RAIN_GROUPS + group] = part((*moved - camera) / layer.size.as_dvec3()).extend(0.0);
        }
    }
    let mut near: Vec<_> = lights
        .iter()
        .map(|light| (light, Vec3::from(light.position) - view.camera))
        .map(|(light, at)| ((at - (ahead * 10.0).extend(0.0)).length() - light.range, light, at))
        .filter(|(gap, ..)| *gap < 60.0)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut used = 0;
    for ((_, light, at), out) in near.into_iter().zip(&mut out.lights) {
        out.place = at.extend(light.range);
        out.direction = Vec3::from(light.direction).normalize_or(Vec3::NEG_Z).extend(light.outer_cos);
        out.colour = Vec3::from(light.color).extend(light.inner_cos);
        used += 1;
    }
    out.light = rain.light.extend(used as f32);
    let camera = view.camera.truncate();
    let covers = roofs.iter().filter(|roof| {
        let [x0, y0, x1, y1] = roof.bounds;
        (3..=16).contains(&roof.polygon.len())
            && camera.distance(camera.clamp(Vec2::new(x0, y0), Vec2::new(x1, y1))) < REACH
    });
    for (roof, out_roof) in covers.zip(&mut out.roofs) {
        let from = |x: f32, y: f32| Vec2::new(x, y) - camera;
        let [x0, y0, x1, y1] = roof.bounds;
        out_roof.bounds = Vec4::from((from(x0, y0), from(x1, y1)));
        let every = f32::from(u8::from(roof.ceiling == 0.0));
        out_roof.info = Vec4::new(roof.ceiling - view.camera.z, roof.polygon.len() as f32, every, 0.0);
        for (index, [x, y]) in roof.polygon.iter().enumerate() {
            let at = from(*x, *y);
            let point = &mut out_roof.points[index / 2];
            *point = match index % 2 {
                0 => at.extend(0.0).extend(0.0),
                _ => Vec4::new(point.x, point.y, at.x, at.y),
            };
        }
        out.splash.z += 1.0;
    }
    out
}

struct Slot {
    buffer: wgpu::Buffer,
    groups: BindCache<wgpu::TextureView, wgpu::BindGroup>,
}

pub struct RainPass {
    shader: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    /// The drops' and the splashes', per target format.
    pipelines: HashMap<wgpu::TextureFormat, [wgpu::RenderPipeline; 2]>,
    slots: [Slot; VIEWS],
    next: usize,
    rain: Option<Rainfall>,
    lights: Vec<LocalLight>,
    roofs: Vec<FogShelter>,
    /// What the next [`Self::draw`] binds and how many drops and splashes it draws.
    ready: Option<(wgpu::BindGroup, [u32; 2])>,
    cache: Option<wgpu::PipelineCache>,
}

impl RainPass {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, cache: Option<&wgpu::PipelineCache>) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("falling rain"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("falling rain"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("falling rain"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/rainfall.wgsl").into()),
        });
        let slots = std::array::from_fn(|_| Slot {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("falling rain"),
                size: std::mem::size_of::<Block>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            groups: BindCache::default(),
        });
        let mut pass = Self {
            shader,
            layout,
            pipeline_layout,
            pipelines: HashMap::new(),
            slots,
            next: 0,
            rain: None,
            lights: Vec::new(),
            roofs: Vec::new(),
            ready: None,
            cache: cache.cloned(),
        };
        pass.use_format(device, format);
        pass
    }

    /// The rain of the following pictures, the lamps that light it and the roofs it does not fall under.
    pub fn upload(&mut self, rain: Option<&Rainfall>, lights: &[LocalLight], roofs: &[FogShelter]) {
        self.rain = rain.copied().filter(|rain| rain.amount > 0.0);
        self.lights.clear();
        self.roofs.clear();
        if self.rain.is_some() {
            self.lights.extend(lights.iter().filter(|light| light.valid()));
            self.roofs.extend_from_slice(roofs);
        }
    }

    /// Makes the pipelines for pictures of `format`, if there are none yet.
    pub fn use_format(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        if self.pipelines.contains_key(&format) {
            return;
        }
        let fragment = match is_srgb(format) {
            true => "fs_main_srgb",
            false => "fs_main",
        };
        let pipelines = ["vs_drop", "vs_splash"].map(|vertex| {
            crate::compile::render(
                device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("falling rain"),
                    layout: Some(&self.pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &self.shader,
                        entry_point: Some(vertex),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleStrip,
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: None,
                    multisample: Default::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &self.shader,
                        entry_point: Some(fragment),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format,
                            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: write_mask(format),
                        })],
                    }),
                    multiview_mask: None,
                    cache: self.cache.as_ref(),
                },
            )
        });
        self.pipelines.insert(format, pipelines);
    }

    /// Get ready to draw into a picture of `format` whose scene left `depth` (reverse Z). Returns whether it rains.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &RainView,
        depth: &wgpu::TextureView,
        format: wgpu::TextureFormat,
    ) -> bool {
        self.ready = None;
        let Some(rain) = self.rain else { return false };
        self.use_format(device, format);
        let block = block(&rain, view, &self.lights, &self.roofs);
        self.next = (self.next + 1) % VIEWS;
        let slot = &mut self.slots[self.next];
        queue.write_buffer(&slot.buffer, 0, bytemuck::bytes_of(&block));
        let group = slot.groups.get_or_insert_with(depth, depth, || {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("falling rain"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: slot.buffer.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) },
                ],
            })
        });
        let splashes = (SPLASHES as f32 * rain.amount) as u32;
        self.ready = Some((group.clone(), [counts(rain.amount).iter().sum(), splashes]));
        true
    }

    /// Draw what [`Self::prepare`] made ready over `target`.
    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, format: wgpu::TextureFormat) {
        let (Some((group, counts)), Some(pipelines)) = (&self.ready, self.pipelines.get(&format)) else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("falling rain"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, group, &[]);
        for (pipeline, count) in pipelines.iter().zip(counts).rev() {
            pass.set_pipeline(pipeline);
            pass.draw(0..4, 0..*count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::evenness;

    #[test]
    fn distant_rain_is_even_by_day_in_town_and_as_before_at_night_and_at_speed() {
        assert_eq!([evenness(0.0, 0.0), evenness(0.5, 17.0)], [1.0; 2]);
        assert_eq!([evenness(1.0, 0.0), evenness(0.0, 48.0)], [0.0; 2]);
    }
}

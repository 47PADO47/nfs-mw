//! The noise-free images that guide DLSS Ray Reconstruction: normals with roughness, diffuse and specular albedo,
//! and how far away the reflections are.
use super::super::post::PassContext;
use super::super::surface::targets::{Targets, mirror};
use super::super::temporal::TemporalFrame;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    clip_to_world: [f32; 16],
    camera: [f32; 4],
}

/// The images of one render size and the surfaces they are made from.
struct Images {
    surfaces: [wgpu::TextureView; 4],
    views: [wgpu::TextureView; 4],
    group: wgpu::BindGroup,
}

pub(super) struct Guides {
    pipeline: wgpu::ComputePipeline,
    params: wgpu::Buffer,
    images: Option<Images>,
    /// Read in place of the reflection rays' image while there is none.
    no_mirror: wgpu::TextureView,
}

impl Guides {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ray reconstruction guides"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../shaders/reconstruction_guides.wgsl").into()),
        });
        let pipeline = blackbox_gpu_passes::compile::compute(
            device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("ray reconstruction guides"),
                layout: None,
                module: &module,
                entry_point: Some("guides"),
                compilation_options: Default::default(),
                cache: None,
            },
        );
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ray reconstruction guides"),
            size: size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { pipeline, params, images: None, no_mirror: mirror(device, (1, 1)) }
    }

    /// Write the guides of `surfaces`: normals and roughness, diffuse albedo, specular albedo, reflection distance.
    pub(super) fn encode(
        &mut self,
        ctx: &PassContext<'_>,
        encoder: &mut wgpu::CommandEncoder,
        surfaces: &Targets,
        material: &wgpu::TextureView,
        frame: &TemporalFrame,
    ) -> [&wgpu::TextureView; 4] {
        let params = Params {
            clip_to_world: frame.unjittered.inverse().to_cols_array(),
            camera: frame.camera_to_world.w_axis.to_array(),
        };
        ctx.queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
        let mirror = surfaces.mirror.as_ref().unwrap_or(&self.no_mirror);
        let sources = [&surfaces.depth, &surfaces.normals, material, mirror];
        let made = self.images.take().filter(|images| images.surfaces.iter().eq(sources));
        let images = self.images.insert(
            made.unwrap_or_else(|| Images::new(ctx.device, &self.pipeline, &self.params, sources, surfaces.size)),
        );
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("ray reconstruction guides"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &images.group, &[]);
        pass.dispatch_workgroups(surfaces.size.0.div_ceil(8), surfaces.size.1.div_ceil(8), 1);
        images.views.each_ref()
    }
}

impl Images {
    fn new(
        device: &wgpu::Device,
        pipeline: &wgpu::ComputePipeline,
        params: &wgpu::Buffer,
        surfaces: [&wgpu::TextureView; 4],
        size: (u32, u32),
    ) -> Self {
        let make = |label, format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let views = [
            make("guide normals and roughness", wgpu::TextureFormat::Rgba16Float),
            make("guide diffuse albedo", wgpu::TextureFormat::Rgba8Unorm),
            make("guide specular albedo", wgpu::TextureFormat::Rgba8Unorm),
            make("guide reflection distance", wgpu::TextureFormat::R32Float),
        ];
        let [depth, normals, material, mirror] = surfaces;
        let [normal, diffuse, specular, distance] = &views;
        let bound = [depth, normals, material, normal, diffuse, specular, mirror, distance];
        let textures = bound.into_iter().enumerate().map(|(index, view)| wgpu::BindGroupEntry {
            binding: index as u32 + 1,
            resource: wgpu::BindingResource::TextureView(view),
        });
        let entries: Vec<_> =
            std::iter::once(wgpu::BindGroupEntry { binding: 0, resource: params.as_entire_binding() })
                .chain(textures)
                .collect();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ray reconstruction guides"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        Self { surfaces: surfaces.map(Clone::clone), views, group }
    }
}

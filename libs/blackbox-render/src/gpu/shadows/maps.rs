//! Shared receiver bindings. Disabled shadows use a tiny placeholder; quality sizes the real atlas.
use super::fit::Params;
use wgpu::util::DeviceExt;

pub(in crate::gpu) struct Maps {
    pub resolution: u32,
    pub detail_resolution: Option<u32>,
    pub layer_count: u32,
    pub buffer: wgpu::Buffer,
    pub view: wgpu::TextureView,
    pub(in crate::gpu) detail: wgpu::TextureView,
    pub layers: Vec<wgpu::TextureView>,
    pub sampler: wgpu::Sampler,
    pub fallback: wgpu::BindGroup,
    pub contact: wgpu::TextureView,
    pub ambient: wgpu::TextureView,
    pub cloud: wgpu::TextureView,
    pub local: wgpu::TextureView,
    pub bounce: wgpu::TextureView,
    pub surface: crate::gpu::surface_layers::Views,
    pub(super) dummy: wgpu::Buffer,
}

impl Maps {
    pub(in crate::gpu) fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        resolution: u32,
        layer_count: u32,
        detail_resolution: Option<u32>,
        (contact, ambient): (Option<wgpu::TextureView>, Option<wgpu::TextureView>),
        surface: Option<crate::gpu::surface_layers::Views>,
    ) -> Self {
        let surface = surface.unwrap_or_else(|| crate::gpu::surface_layers::Views::empty(device));
        let contact = contact.unwrap_or_else(|| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("disabled contact mask"),
                    size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::R8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        });
        let ambient = ambient.unwrap_or_else(|| crate::gpu::surface::mask(device, (1, 1), "disabled ambient mask"));
        let cloud = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("cloud sunlight transmission"),
                size: wgpu::Extent3d { width: 256, height: 256, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let (view, detail, layers) = match detail_resolution {
            Some(size) => {
                let (detail, mut layers) = atlas(device, size, 2);
                let (view, distant) = atlas(device, resolution, layer_count - 2);
                layers.extend(distant);
                (view, detail, layers)
            }
            None => {
                let (view, layers) = atlas(device, resolution, layer_count);
                (view.clone(), view, layers)
            }
        };
        let local = atlas(device, 1, 4).0;
        let bounce = crate::gpu::bounce::placeholder(device);
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("shadow receiver data"),
            contents: &vec![0; size_of::<Params>() + size_of::<super::local::Params>()],
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("spatial shadow comparison"),
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let dummy = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("unused scene material"),
            contents: &[0; 80],
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let masks = [&contact, &ambient, &cloud, &local, &bounce];
        let fallback = group(device, layout, &dummy, &buffer, (&view, &detail, &sampler), masks, &surface);
        Self {
            resolution,
            detail_resolution,
            layer_count,
            buffer,
            view,
            detail,
            layers,
            sampler,
            fallback,
            contact,
            ambient,
            cloud,
            local,
            bounce,
            surface,
            dummy,
        }
    }

    pub(in crate::gpu) fn material_group(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        material: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        group(
            device,
            layout,
            material,
            &self.buffer,
            (&self.view, &self.detail, &self.sampler),
            [&self.contact, &self.ambient, &self.cloud, &self.local, &self.bounce],
            &self.surface,
        )
    }
    pub(in crate::gpu) fn set_ambient(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        ambient: wgpu::TextureView,
    ) {
        self.ambient = ambient;
        self.fallback = self.material_group(device, layout, &self.dummy);
    }
    pub(in crate::gpu) fn set_contact(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        contact: wgpu::TextureView,
    ) {
        self.contact = contact;
        self.fallback = self.material_group(device, layout, &self.dummy);
    }
    pub(in crate::gpu) fn set_surface(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        surface: crate::gpu::surface_layers::Views,
    ) {
        self.surface = surface;
        self.fallback = self.material_group(device, layout, &self.dummy);
    }
    pub(in crate::gpu) fn set_bounce(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        bounce: wgpu::TextureView,
    ) {
        self.bounce = bounce;
        self.fallback = self.material_group(device, layout, &self.dummy);
    }
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    material: &wgpu::Buffer,
    buffer: &wgpu::Buffer,
    (view, detail, sampler): (&wgpu::TextureView, &wgpu::TextureView, &wgpu::Sampler),
    [contact, ambient, cloud, local, bounce]: [&wgpu::TextureView; 5],
    surface: &crate::gpu::surface_layers::Views,
) -> wgpu::BindGroup {
    let [maps, pictures, list] = surface.entries(crate::LAYER_BINDING);
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("material and shadow receivers"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: material.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: buffer.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(view) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(sampler) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(contact) },
            wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(ambient) },
            wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(detail) },
            wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(cloud) },
            wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(local) },
            wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(bounce) },
            maps,
            pictures,
            list,
        ],
    })
}

pub(super) fn atlas(device: &wgpu::Device, resolution: u32, count: u32) -> (wgpu::TextureView, Vec<wgpu::TextureView>) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sun shadow maps"),
        size: wgpu::Extent3d { width: resolution, height: resolution, depth_or_array_layers: count },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    let layers = (0..count)
        .map(|i| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: i,
                array_layer_count: Some(1),
                ..Default::default()
            })
        })
        .collect();
    (view, layers)
}

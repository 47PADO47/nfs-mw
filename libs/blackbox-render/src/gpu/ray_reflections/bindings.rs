use super::atlas::Atlas;
use wgpu::util::DeviceExt;
pub(super) const MAX_INSTANCES: usize = 32768;
// Fourteen flag bits encode the shading family/material slot; values 0..4 are non-glossy (4 = WorldWindow).
pub(super) const MAX_MATERIALS: usize = (1 << 14) - 5;
pub(in crate::gpu) const MATERIAL_STRIDE: usize = 112;
pub(super) fn tlas(device: &wgpu::Device, capacity: usize) -> wgpu::Tlas {
    device.create_tlas(&wgpu::CreateTlasDescriptor {
        label: Some("RT reflection TLAS"),
        flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE,
        update_mode: wgpu::AccelerationStructureUpdateMode::Build,
        max_instances: capacity as u32,
    })
}
#[derive(Clone)]
pub(in crate::gpu) struct Bindings {
    pub tlas: wgpu::Tlas,
    pub vertices: wgpu::Buffer,
    pub triangles: wgpu::Buffer,
    pub atlas: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    pub control: wgpu::Buffer,
    pub winding: wgpu::Buffer,
    pub materials: wgpu::Buffer,
    /// Settled light-cache cells read by reflection hits, or a one-cell placeholder while the cache is off.
    pub light_cache: wgpu::Buffer,
    /// The full-detail textures (`detail.rs`).
    pub detail: Vec<wgpu::TextureView>,
    /// Where the rays of the colour pass leave their guide: a single pixel while nothing reads it.
    pub mirror: wgpu::TextureView,
}
pub(super) fn storage(device: &wgpu::Device, label: &str, bytes: &[u8]) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: if bytes.is_empty() { &[0; 64] } else { bytes },
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
    })
}
impl Bindings {
    pub(super) fn new(
        device: &wgpu::Device,
        atlas: &Atlas,
        detail: Vec<wgpu::TextureView>,
        light_cache: wgpu::Buffer,
    ) -> Self {
        let tlas = tlas(device, 1);
        Self {
            tlas,
            vertices: storage(device, "RT empty vertices", &[]),
            triangles: storage(device, "RT empty triangles", &[]),
            atlas: atlas.view.clone(),
            detail,
            mirror: crate::gpu::surface::targets::mirror(device, (1, 1)),
            sampler: atlas.resampler.sampler.clone(),
            materials: storage(device, "RT hit materials", &vec![0; MAX_MATERIALS * MATERIAL_STRIDE]),
            winding: storage(device, "RT instance winding", &vec![0; MAX_INSTANCES * 8]),
            light_cache,
            control: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("RT scene control"),
                contents: &[0; 48],
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            }),
        }
    }
    /// The reflection uniform group: globals, scene control, the guide the rays leave and the
    /// read-only light cache (`reflection_layouts`).
    pub(super) fn reflection_uniforms(&self, device: &wgpu::Device, globals: &wgpu::Buffer) -> wgpu::BindGroup {
        let layout = reflection_uniform_layout(device);
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("RT reflection uniforms"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: self.control.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&self.mirror) },
                wgpu::BindGroupEntry { binding: 3, resource: self.light_cache.as_entire_binding() },
            ],
        })
    }
    /// The groups every pass with rays binds: what the rays read, then the uniforms (`layouts`).
    pub(super) fn groups(&self, device: &wgpu::Device, globals: &wgpu::Buffer) -> [wgpu::BindGroup; 2] {
        let detail: Vec<_> = self.detail.iter().collect();
        let scene = [
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureViewArray(&detail) },
            wgpu::BindGroupEntry { binding: 1, resource: self.tlas.as_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: self.vertices.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 3, resource: self.triangles.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&self.atlas) },
            wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            wgpu::BindGroupEntry { binding: 6, resource: self.winding.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 7, resource: self.materials.as_entire_binding() },
        ];
        let uniforms = [
            wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: self.control.as_entire_binding() },
        ];
        let [scene_layout, uniform_layout] = &layouts(device);
        let group = |label, layout, entries: &[wgpu::BindGroupEntry<'_>]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(label), layout, entries })
        };
        [group("RT scene", scene_layout, &scene), group("RT uniforms", uniform_layout, &uniforms)]
    }
}

/// The group of the ray scene in a pass that draws materials with rays. When a draw changes a group, wgpu binds every
/// later one again and looks at each texture, buffer and acceleration structure in it, so the scene goes first.
pub(in crate::gpu) const SCENE_GROUP: u32 = 0;
/// The group of the uniforms in such a pass. A group with an array may hold no uniform buffer, so they are apart.
pub(in crate::gpu) const UNIFORM_GROUP: u32 = 4;

/// `source`, a shader that keeps the view's globals in group 0, with them in [`UNIFORM_GROUP`].
pub(in crate::gpu) fn with_uniform_group(source: &str) -> String {
    source.replace("@group(0)", &format!("@group({UNIFORM_GROUP})"))
}

/// The layouts of [`Bindings::groups`].
pub(in crate::gpu) fn layouts(device: &wgpu::Device) -> [wgpu::BindGroupLayout; 2] {
    let stages = wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE;
    let rays = wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE;
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
    let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
    let table = |binding| entry(binding, rays, buffer(wgpu::BufferBindingType::Storage { read_only: true }));
    let texture = |view_dimension| wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension,
        multisampled: false,
    };
    let scene = [
        wgpu::BindGroupLayoutEntry {
            count: std::num::NonZeroU32::new(super::detail::SLOTS),
            ..entry(0, rays, texture(wgpu::TextureViewDimension::D2))
        },
        entry(1, rays, wgpu::BindingType::AccelerationStructure { vertex_return: false }),
        table(2),
        table(3),
        entry(4, rays, texture(wgpu::TextureViewDimension::D2Array)),
        entry(5, rays, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        table(6),
        table(7),
    ];
    let uniform = buffer(wgpu::BufferBindingType::Uniform);
    let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries })
    };
    let uniforms = [entry(0, stages, uniform), entry(1, rays, uniform)];
    [layout("RT scene", &scene), layout("RT uniforms", &uniforms)]
}

/// The layouts for reflection passes (roads and cars): the shared scene, plus the uniform group carrying the
/// guide and the read-only light cache. Separate from [`layouts`] so `bounce_trace` never binds the cache read-only and read-write
/// in the same compute pass.
pub(in crate::gpu) fn reflection_layouts(device: &wgpu::Device) -> [wgpu::BindGroupLayout; 2] {
    let [scene, _] = layouts(device);
    [scene, reflection_uniform_layout(device)]
}

fn reflection_uniform_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
    let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
    let uniform = buffer(wgpu::BufferBindingType::Uniform);
    let cells = buffer(wgpu::BufferBindingType::Storage { read_only: true });
    let mirror = wgpu::BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format: crate::gpu::surface::targets::MIRROR_FORMAT,
        view_dimension: wgpu::TextureViewDimension::D2,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("RT reflection uniforms"),
        entries: &[
            entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, uniform),
            entry(1, wgpu::ShaderStages::FRAGMENT, uniform),
            entry(2, wgpu::ShaderStages::FRAGMENT, mirror),
            entry(3, wgpu::ShaderStages::FRAGMENT, cells),
        ],
    })
}

//! What the world passes (effects, soft particles) share with the scene: the globals uniform, the bind
//! group layouts they are built against, the texture sampler and the target formats.

/// The depth format of the scene and of every depth-tested pass: reverse-Z (1 near, 0 far).
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// The preferred HDR colour format of an offscreen scene image.
pub const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Which channels the world pipelines write into `format`. The offscreen HDR image keeps the alpha the
/// scene blends; any other target is cleared to alpha 1 and keeps it, so a scene drawn straight into the
/// surface is opaque whatever the compositor's alpha mode.
pub fn write_mask(format: wgpu::TextureFormat) -> wgpu::ColorWrites {
    match format == HDR_FORMAT {
        true => wgpu::ColorWrites::ALL,
        false => wgpu::ColorWrites::COLOR,
    }
}

/// Whether `format`'s colour channels are sRGB-encoded (the hardware decodes on sample and encodes on
/// write). The shaders here compute gamma-space colour directly, like the games' own renderer; a
/// renderer whose render target view happens to be sRGB (a window surface, typically) must pick the
/// `_srgb` fragment entry point of each pass, which gamma-decodes its output once so the hardware's
/// write-encode reproduces the same bytes a plain UNORM target would get. A renderer that draws
/// straight into a UNORM surface (native) never sees an sRGB format here and needs no such entry point.
pub fn is_srgb(format: wgpu::TextureFormat) -> bool {
    matches!(
        format,
        wgpu::TextureFormat::Rgba8UnormSrgb
            | wgpu::TextureFormat::Bgra8UnormSrgb
            | wgpu::TextureFormat::Bc1RgbaUnormSrgb
            | wgpu::TextureFormat::Bc2RgbaUnormSrgb
            | wgpu::TextureFormat::Bc3RgbaUnormSrgb
            | wgpu::TextureFormat::Bc7RgbaUnormSrgb
    )
}

/// The vertex layout of [`blackbox_gfx::EffectVertex`] as the effect shaders read it: position (location
/// 0), colour (1), uv (2) and the detail pair (3, age and seed).
pub const EFFECT_VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4, 2 => Float32x2, 3 => Float32x2];

/// A reverse-Z depth image of `width` x `height` (at least 1x1) that can be rendered to and sampled as a
/// depth texture, which is what the soft-particle pass needs.
pub fn create_depth(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("depth"),
            size: wgpu::Extent3d { width: width.max(1), height: height.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

/// The `Globals` uniform of the world shaders (bind group 0, binding 0): the camera and the fog.
///
/// The layout is the same in the scene shader and in `effects.wgsl` / `soft_particles.wgsl`, so a renderer
/// that draws the scene itself writes one block per frame and every pass reads it.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Globals {
    /// World to clip space (reverse-Z).
    pub view_proj: [[f32; 4]; 4],
    /// xyz = camera position, w = 1.
    pub camera_pos: [f32; 4],
    /// xyz = unit direction towards the light, w = authored world-material enable. The effect shaders do not read it.
    pub light_dir: [f32; 4],
    /// rgb = fog colour, w = authored ambient intensity.
    pub fog_color: [f32; 4],
    /// x = fog start, y = fog end (both in world units; `f32::MAX` turns fog off), z = texture LOD bias.
    pub fog_range: [f32; 4],
    /// xyz = Rayleigh coefficients per channel, w = 1 when the scattering fog is on, 0 for the linear fog.
    /// Read by the world surface shaders; the effect shaders read only the block above.
    pub scatter_rayleigh: [f32; 4],
    /// xyz = Mie coefficients per channel, w = the Mie anisotropy `g`.
    pub scatter_mie: [f32; 4],
    /// xyz = unit direction towards the sun, w = view-distance scattering multiplier.
    pub to_sun: [f32; 4],
    /// xyz = ambient colour of the world surfaces, w = 1 when the lighting colours are on, 0 for the fixed terms.
    pub surface_ambient: [f32; 4],
    /// xyz = diffuse colour of the world surfaces; w = in-scattering intensity.
    pub surface_diffuse: [f32; 4],
    /// World-space camera right, for view-dependent architectural reflections.
    pub camera_right: [f32; 4],
    /// Source-world clipping plane; zero disables clipping.
    pub clip_plane: [f32; 4],
    /// Surface dampness and animation time in seconds, followed by padding.
    pub water: [f32; 4],
    /// Ground fog (`weather_fog.wgsl`): base height, thinning per metre, sight in metres, glow towards the sun.
    pub air: [f32; 4],
}

/// The globals buffer with its bind group, and the layouts and sampler that textured draws use.
///
/// A renderer that owns its own scene pipelines builds one of these and builds those pipelines against
/// [`Self::globals_layout`] and [`Self::texture_layout`]; a renderer that only calls the passes builds one
/// to have a buffer to write [`Globals`] into and a bind group layout for its effect textures.
pub struct WorldBindings {
    /// The [`Globals`] uniform; write it with `Queue::write_buffer` once per frame.
    pub globals: wgpu::Buffer,
    /// Layout of group 0: one uniform buffer, visible to vertex and fragment stages.
    pub globals_layout: wgpu::BindGroupLayout,
    /// Group 0 bound to [`Self::globals`]; set it on the render pass before drawing the world passes.
    pub globals_bind_group: wgpu::BindGroup,
    /// Layout of group 1 for textured draws: a filterable 2D float texture (binding 0) and a sampler (1).
    pub texture_layout: wgpu::BindGroupLayout,
    /// The repeating, anisotropic sampler used for world textures.
    pub sampler: wgpu::Sampler,
}

impl WorldBindings {
    pub fn new(device: &wgpu::Device) -> Self {
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let globals_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &globals_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }],
        });
        let texture_layout = texture_layout(device);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        Self { globals, globals_layout, globals_bind_group, texture_layout, sampler }
    }
}

/// The layout of one sampled texture and its sampler (fragment stage).
pub(crate) fn texture_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("texture"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hdr_image_keeps_alpha_and_other_targets_stay_opaque() {
        assert_eq!(write_mask(HDR_FORMAT), wgpu::ColorWrites::ALL);
        assert_eq!(write_mask(wgpu::TextureFormat::Bgra8Unorm), wgpu::ColorWrites::COLOR);
    }

    #[test]
    fn globals_match_the_wgsl_block() {
        // One matrix and thirteen explicitly aligned vectors.
        assert_eq!(std::mem::size_of::<Globals>(), 272);
    }

    #[test]
    fn only_the_srgb_variants_need_gamma_decoded_output() {
        assert!(is_srgb(wgpu::TextureFormat::Bgra8UnormSrgb));
        assert!(is_srgb(wgpu::TextureFormat::Rgba8UnormSrgb));
        assert!(!is_srgb(wgpu::TextureFormat::Bgra8Unorm));
        assert!(!is_srgb(HDR_FORMAT));
    }
}

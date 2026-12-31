//! Directional sky inputs for bounce-light and path-tracing miss rays (`bounce_sky.wgsl`, `bounce_sky_mean.wgsl`).
use blackbox_gfx::{FrameParams, SkyState};
use glam::Vec3;
use wgpu::util::DeviceExt;

/// Matches the trailing sky fields of `Bounce` in `bounce_common.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct SkyUniforms {
    /// Towards the sky sun (`xyz`); 1 when `celestial_sun` is supplied (`w`).
    pub sky_sun: [f32; 4],
    /// Horizon fog colour in display space (`rgb`); ground fog veil amount (`w`).
    pub sky_fog: [f32; 4],
    /// Cloud coverage (`x`), sunset warmth (`y`), sky brightness (`z`), night blend (`w`).
    pub sky_params: [f32; 4],
    /// Directional sky active (`x`), cloud map ready (`y`), weather fog glow (`z`), the factor holds the traced sky (`w`).
    pub sky_flags: [f32; 4],
}

/// Persistent GPU resources owned by `BounceLight` for sampling the rendered sky on miss rays.
pub(super) struct SkyResources {
    /// 1x1 `Rgba16Float` clear-sky placeholder `(0, 0, 0, 1)` used when the shared cloud map has not been built yet.
    pub placeholder: wgpu::TextureView,
    /// Azimuth-wrapping linear sampler matching `sky/cloud_map.rs`.
    pub sampler: wgpu::Sampler,
    /// One `vec4<f32>` holding the per-frame sky normalisation scale computed by `compute_sky_scale`.
    pub scale: wgpu::Buffer,
}

impl SkyResources {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bounce sky placeholder"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        // Four IEEE 754 binary16 lanes: (0.0, 0.0, 0.0, 1.0) = zero cloud radiance, full transmittance.
        let clear_texel: [u16; 4] = [0, 0, 0, 0x3c00];
        queue.write_texture(
            texture.as_image_copy(),
            bytemuck::cast_slice(&clear_texel),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(8), rows_per_image: Some(1) },
            texture.size(),
        );
        let placeholder = texture.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("bounce sky clouds"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let scale = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("bounce sky scale"),
            contents: bytemuck::cast_slice(&[1.0_f32; 4]),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        Self { placeholder, sampler, scale }
    }
}

/// Pack the enhanced-sky parameters for `bounce_sky.wgsl`, or zeroed disabled flags when enhanced sky is off.
pub(super) fn uniforms(frame: &FrameParams, state: Option<SkyState>, cloud_ready: bool) -> SkyUniforms {
    let Some(state) = state.map(SkyState::sanitized).filter(|s| s.enhanced) else {
        return bytemuck::Zeroable::zeroed();
    };
    let raw_sun = match state.celestial_sun {
        Some(v) => Vec3::from_array(v),
        None => frame.scattering.map_or(-frame.light_dir, |s| s.to_sun),
    };
    let sun = match raw_sun.length_squared() > 1e-6 {
        true => raw_sun.normalize(),
        false => Vec3::Z,
    };
    let has_celestial = f32::from(u8::from(state.celestial_sun.is_some()));
    let fog_srgb = Vec3::from_array(frame.clear_color).clamp(Vec3::ZERO, Vec3::ONE);
    let coverage = match state.cloud_coverage.is_finite() {
        true => state.cloud_coverage.clamp(0.0, 1.0),
        false => 0.0,
    };
    let air_glow = frame.scattering.map_or(0.0, |s| s.bank.glow);
    SkyUniforms {
        sky_sun: sun.extend(has_celestial).to_array(),
        sky_fog: fog_srgb.extend(state.fog).to_array(),
        sky_params: [coverage, state.sky_sunset_warmth, state.sky_brightness, state.night_amount],
        sky_flags: [1.0, f32::from(u8::from(cloud_ready)), air_glow, 0.0],
    }
}

/// Two vectors summarising the sky state so the light cache resets after abrupt weather or time jumps.
pub(super) fn cache_key(uniforms: &SkyUniforms) -> [Vec3; 2] {
    [
        Vec3::new(uniforms.sky_flags[0], uniforms.sky_params[0], uniforms.sky_params[1]),
        Vec3::new(uniforms.sky_sun[0], uniforms.sky_sun[1], uniforms.sky_sun[2]),
    ]
}

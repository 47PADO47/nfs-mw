//! Tangent-space material layout and blend/depth pipelines.

use super::super::{
    cull::Face, draw_list::instance_view::instance_layout, pipelines::VERTEX_ATTRIBUTES, resources::DEPTH_FORMAT,
    targets::write_mask,
};
use blackbox_gfx::BlendMode;

pub(super) fn material_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let texture = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let uniform = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let entries = vec![
        texture(0),
        texture(1),
        texture(2),
        wgpu::BindGroupLayoutEntry {
            binding: 3,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
        uniform(4),
        uniform(5),
        texture(6),
        uniform(7),
        texture(8),
        wgpu::BindGroupLayoutEntry {
            binding: 9,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 10,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::Cube,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 11,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 12,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::Cube,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 13,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        },
        uniform(14),
        uniform(15),
        // The road surface detail field (`detail.rs`).
        wgpu::BindGroupLayoutEntry {
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            ..texture(16)
        },
    ];
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("normal scenery material"),
        entries: &entries,
    })
}

/// How the wet-road redraw traces its reflections.
#[derive(Clone, Copy)]
pub(in crate::gpu) struct Rays {
    /// Opaque draws also write the guide of their reflections (`ray_guide.wgsl`).
    pub guided: bool,
    /// Its hits are lit by path tracing.
    pub paths: bool,
}

/// `store`: the shader reads its instances from the instance store, through a slot per instance. `clip`: the
/// variant that discards fragments behind the view's clip plane (a planar-reflection capture). `rays`: the shader is
/// that of the ray traced wet roads.
#[allow(clippy::too_many_arguments)]
pub(in crate::gpu) fn create(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    (mode, face): (BlendMode, Face),
    tangent: bool,
    store: bool,
    clip: bool,
    rays: Option<Rays>,
    cache: Option<&wgpu::PipelineCache>,
) -> wgpu::RenderPipeline {
    let screen_mask = f64::from(u8::from(crate::gpu::pipelines::reads_screen_shadow_mask(mode)));
    let mut constants = vec![("CLIP_PLANE", f64::from(u8::from(clip))), ("SCREEN_SHADOW_MASK", screen_mask)];
    constants.extend(rays.map(|rays| ("PATHS", f64::from(u8::from(rays.paths)))));
    let options = || wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() };
    let (entry, blend, depth_write) = match mode {
        BlendMode::Opaque if rays.is_some_and(|rays| rays.guided) => ("fs_opaque_guided", None, true),
        BlendMode::Opaque => ("fs_opaque", None, true),
        BlendMode::AlphaTest => ("fs_alpha_test", None, true),
        BlendMode::AlphaBlend | BlendMode::AlphaOverlay => ("fs_blend", Some(wgpu::BlendState::ALPHA_BLENDING), false),
        BlendMode::Subtractive => ("fs_blend", Some(crate::gpu::pipelines::SUBTRACTIVE), false),
        BlendMode::Additive => (
            "fs_blend",
            Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::OVER,
            }),
            false,
        ),
    };
    let mut buffers = vec![
        Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<blackbox_gfx::Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &VERTEX_ATTRIBUTES,
        }),
        Some(instance_layout(store)),
    ];
    if tangent {
        buffers.push(Some(wgpu::VertexBufferLayout {
            array_stride: 16,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![8 => Float32x4],
        }));
    }
    blackbox_gpu_passes::compile::render(
        device,
        &wgpu::RenderPipelineDescriptor {
            label: Some(&format!("normal scenery {mode:?}")),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_main"),
                compilation_options: options(),
                buffers: &buffers,
            },
            primitive: wgpu::PrimitiveState { cull_mode: face.cull_mode(), ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(depth_write),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(entry),
                compilation_options: options(),
                targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: write_mask(format) })],
            }),
            multiview_mask: None,
            cache,
        },
    )
}

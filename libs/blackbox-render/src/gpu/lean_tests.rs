//! What is built and allocated when the optional costs are off (GPU checks on a real backend):
//! the pass list, the post chain's images and the scene pipelines.

use super::cull::Face;
use super::post::{PassContext, PostChain};
use super::resources::Shared;
use super::targets::{FrameTargets, HDR_FORMAT};
use super::variants::Kind;
use crate::{Antialiasing, BlendMode, GlossyMaterialHandle, PostSettings, Shading, Tonemap};

#[test]
#[ignore = "needs a Vulkan GPU"]
fn lean_configuration_vulkan() {
    check(wgpu::Backends::VULKAN);
}

#[cfg(target_os = "windows")]
#[test]
#[ignore = "needs a Direct3D 12 GPU"]
fn lean_configuration_dx12() {
    check(wgpu::Backends::DX12);
}

fn gpu(backend: wgpu::Backends) -> (wgpu::Device, wgpu::Queue) {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = backend;
    let instance = wgpu::Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: None,
        apply_limit_buckets: false,
    }))
    .expect("test GPU adapter");
    let required_limits =
        wgpu::Limits { max_sampled_textures_per_shader_stage: super::init::SAMPLED_TEXTURES, ..Default::default() };
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_limits, ..Default::default() }))
        .unwrap()
}

/// Run `chain` once over a fresh scene image of `size` into an output of the same size.
fn run(device: &wgpu::Device, queue: &wgpu::Queue, chain: &mut PostChain, size: (u32, u32)) {
    let scene = FrameTargets::new(device, HDR_FORMAT, size);
    let output = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("lean test output"),
        size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = output.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let ctx = PassContext {
        device,
        queue,
        scene: &scene,
        output_size: size,
        temporal: None,
        guides: None,
        motion: None,
        frame_generation: false,
        secondary_view: false,
        flash: Default::default(),
        night: 0.0,
        dlss_model: 0,
        reconstruction_preset: 0,
        warming: false,
        prefix: None,
        rain: None,
    };
    chain.encode(&ctx, &mut encoder, (&view, wgpu::TextureFormat::Rgba8Unorm));
    queue.submit([encoder.finish()]);
}

fn check(backend: wgpu::Backends) {
    let _gpu = crate::gpu::test_support::serial();
    let (device, queue) = gpu(backend);
    let size = (32, 32);

    // Everything off: no pass, only the output copy, which allocates no ping-pong image.
    let mut chain = PostChain::new(&device, None);
    assert!(chain.names().is_empty());
    assert!(!chain.has_passes());
    run(&device, &queue, &mut chain, size);
    assert_eq!(chain.scratch_count(), 0, "no pass: the copy reads the scene and writes the output");
    assert!(!chain.set_effects(&device, PostSettings::default()), "the defaults add nothing");
    assert!(chain.names().is_empty());

    // Every effect: the tone map folds into the bloom composite, so two render-size passes run (bloom, then FXAA
    // into the output) and one ping-pong image is enough.
    let all = PostSettings {
        tonemap: Tonemap::Aces,
        bloom_intensity: 0.5,
        antialiasing: Antialiasing::Fxaa,
        ..PostSettings::default()
    };
    assert!(chain.set_effects(&device, all));
    assert!(chain.has_passes());
    run(&device, &queue, &mut chain, size);
    assert_eq!(chain.scratch_count(), 1);

    // One effect writes the output directly, so the images of the removed passes are freed on the next frame.
    let fxaa = PostSettings { antialiasing: Antialiasing::Fxaa, ..PostSettings::default() };
    assert!(chain.set_effects(&device, fxaa));
    run(&device, &queue, &mut chain, size);
    assert_eq!(chain.scratch_count(), 0, "a single pass reads the scene and writes the output");
    assert!(chain.set_effects(&device, PostSettings::default()));
    run(&device, &queue, &mut chain, size);
    assert!(chain.names().is_empty());
    assert_eq!(chain.scratch_count(), 0, "the images of removed passes do not linger");

    // The scene pipelines: a format gets its own set when first used, glossy ones only on request.
    let shared = Shared::new(&device);
    let (surface, hdr) = (wgpu::TextureFormat::Rgba8Unorm, HDR_FORMAT);
    let mut pipelines = super::pipelines::Pipelines::new(&device, surface, &shared, None);
    let mut builder = super::variants::Builder::default();
    let get = |p: &super::pipelines::Pipelines, blend, shading| p.get(blend, shading, false, Face::Both).is_some();
    let glossy = Shading::Glossy(GlossyMaterialHandle::ANY);
    pipelines.use_format(&mut builder, surface, false);
    builder.build_marked();
    assert_eq!(pipelines.count(surface), 0, "nothing is built before a mesh wants it");
    assert!(
        get(&pipelines, BlendMode::AlphaBlend, Shading::Lit) && get(&pipelines, BlendMode::AlphaOverlay, Shading::Lit)
    );
    assert_eq!(pipelines.count(surface), 1, "an overlay shares the pipeline of the other see-through draws");
    assert!(!get(&pipelines, BlendMode::Opaque, glossy) && !pipelines.has_glossy(), "no glossy shader is compiled");
    pipelines.use_format(&mut builder, hdr, false);
    builder.mark(Kind::Scene, super::pipelines::index(BlendMode::Opaque, Shading::Prelit, Face::Front));
    builder.build_marked();
    assert_eq!((pipelines.count(surface), pipelines.count(hdr)), (2, 1), "a mark counts for every format");
    pipelines.use_format(&mut builder, surface, true);
    assert!(pipelines.has_glossy() && get(&pipelines, BlendMode::Opaque, glossy));
    assert_eq!((pipelines.count(surface), pipelines.count(hdr)), (3, 1), "only surface gains glossy");
}

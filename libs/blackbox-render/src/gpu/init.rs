//! Instance, surface, adapter and device setup.

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use super::output::Output;
use super::{Renderer, capture, dx12_compiler, instances, pipelines, post, resources, slots::Slots, targets};
use crate::caps::native_capabilities;
use crate::{Backend, DEFAULT_RENDER_SCALE, PixelFormat, RenderError, RendererOptions, TextureDesc};
use blackbox_gfx::{BackendInfo, GraphicsApi, GraphicsSettings};

#[cfg(all(windows, feature = "streamline", streamline_sdk))]
type DlssRuntime = Option<super::dlss::Runtime>;
#[cfg(not(all(windows, feature = "streamline", streamline_sdk)))]
type DlssRuntime = ();

fn create_instance(desc: wgpu::InstanceDescriptor, backend: Backend) -> (wgpu::Instance, DlssRuntime) {
    #[cfg(all(windows, feature = "streamline", streamline_sdk))]
    let mut desc = desc;
    #[cfg(all(windows, feature = "streamline", streamline_sdk))]
    if matches!(backend, Backend::Auto | Backend::Vulkan | Backend::Dx12) {
        match super::dlss::Runtime::create(&mut desc, backend == Backend::Dx12) {
            Ok((instance, runtime)) => return (instance, Some(runtime)),
            Err(error) => log::warn!("DLSS unavailable: {error}"),
        }
    }
    let _ = backend;
    (wgpu::Instance::new(desc), DlssRuntime::default())
}

fn attach_dlss(renderer: &mut Renderer, runtime: DlssRuntime) {
    #[cfg(all(windows, feature = "streamline", streamline_sdk))]
    {
        let _trace = blackbox_trace::scope("Start: DLSS");
        renderer.dlss = runtime;
        if let Some(runtime) = &mut renderer.dlss {
            runtime.check(&renderer.device, &renderer.queue);
            if runtime.supported {
                renderer.presentation.status = super::dlss::presentation::capabilities(&renderer.device);
            }
            renderer.caps.frame_generation = renderer.presentation.status.max_generated_frames > 0;
            renderer.caps.reflex = renderer.presentation.status.reflex_available;
            if runtime.supported && renderer.hdr_format == targets::HDR_FORMAT {
                renderer.caps.upscalers.insert(blackbox_gfx::Upscaler::Dlss);
                if renderer.caps.ray_tracing.is_available() && renderer.reconstruction_supported() {
                    let denoiser = Some(blackbox_gfx::Denoiser::DlssRr);
                    renderer.caps.ray_tracing = blackbox_gfx::RtSupport::Available { denoiser };
                }
            }
        }
    }
    #[cfg(not(all(windows, feature = "streamline", streamline_sdk)))]
    let _ = (renderer, runtime);
}

pub(super) fn wgpu_backends(backend: Backend) -> wgpu::Backends {
    match backend {
        Backend::Auto => wgpu::Backends::PRIMARY | wgpu::Backends::GL,
        Backend::Vulkan => wgpu::Backends::VULKAN,
        Backend::Dx12 => wgpu::Backends::DX12,
        Backend::Gl => wgpu::Backends::GL,
    }
}

fn api_of(backend: wgpu::Backend) -> GraphicsApi {
    match backend {
        wgpu::Backend::Vulkan => GraphicsApi::Vulkan,
        wgpu::Backend::Dx12 => GraphicsApi::Dx12,
        wgpu::Backend::Gl => GraphicsApi::Gl,
        _ => GraphicsApi::Auto,
    }
}

pub(super) fn create<W>(
    window: W,
    size: (u32, u32),
    display: impl HasDisplayHandle + std::fmt::Debug + Send + Sync + 'static,
    mut options: RendererOptions,
) -> Result<Renderer, RenderError>
where
    W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
{
    let (backend, backends) = dx12_compiler::choose(options.backend, dx12_compiler::installed);
    if backend == options.backend {
        return create_on(window, size, display, options, backends);
    }
    dx12_compiler::report_fallback();
    options.backend = backend;
    create_on(window, size, display, options, backends).map_err(dx12_compiler::explain)
}

fn create_on<W>(
    window: W,
    size: (u32, u32),
    display: impl HasDisplayHandle + std::fmt::Debug + Send + Sync + 'static,
    options: RendererOptions,
    backends: wgpu::Backends,
) -> Result<Renderer, RenderError>
where
    W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
{
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle().with_display_handle(Box::new(display));
    desc.backends = backends;
    #[cfg(all(windows, feature = "streamline", streamline_sdk))]
    let hwnd = window.window_handle().ok().and_then(|handle| match handle.as_raw() {
        raw_window_handle::RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    });
    let (instance, dlss) = {
        let _trace = blackbox_trace::scope("Start: graphics instance");
        create_instance(desc, options.backend)
    };
    #[cfg(all(windows, feature = "streamline", streamline_sdk))]
    let mut dlss = dlss;
    let surface = instance.create_surface(window).map_err(|e| RenderError::Surface(e.to_string()))?;

    let adapter = request_adapter(&instance, Some(&surface), &options)?;
    let (device, queue) = request_device(&adapter)?;

    let mut config = surface
        .get_default_config(&adapter, size.0.max(1), size.1.max(1))
        .ok_or_else(|| RenderError::Surface("the surface is not supported by this adapter".into()))?;
    // The games' art is authored for a non-sRGB D3D9 pipeline: prefer a plain UNORM target.
    let caps = surface.get_capabilities(&adapter);
    if let Some(f) = caps.formats.iter().copied().find(|f| !f.is_srgb()) {
        config.format = f;
    }
    let mailbox = caps.present_modes.contains(&wgpu::PresentMode::Mailbox);
    // The native Direct3D 12 swapchain of the DLSS path knows only the vsync and tearing modes.
    #[cfg(all(windows, feature = "streamline", streamline_sdk))]
    let mailbox = mailbox && options.backend != Backend::Dx12;
    // Mailbox only once the caller asks for it (`Renderer::set_mailbox`).
    config.present_mode = super::output::present_mode(options.vsync, false);
    #[cfg(all(windows, feature = "streamline", streamline_sdk))]
    let dx12 = {
        if let Some(runtime) = &mut dlss {
            let _trace = blackbox_trace::scope("Start: DLSS");
            runtime.check(&device, &queue);
        }
        match (options.backend, dlss.as_ref().is_some_and(|r| r.supported), hwnd) {
            (Backend::Dx12, true, Some(hwnd)) => {
                Some(super::dlss::dx12::Surface::new(hwnd, &device, &config).map_err(RenderError::Surface)?)
            }
            _ => None,
        }
    };
    #[cfg(all(windows, feature = "streamline", streamline_sdk))]
    let native = dx12.is_some();
    #[cfg(not(all(windows, feature = "streamline", streamline_sdk)))]
    let native = false;
    if !native {
        // Copies from and to the swapchain let a still frame show the kept scene image again (`reuse.rs`).
        // A screenshot only needs COPY_SRC, even on surfaces without COPY_DST.
        config.usage |= caps.usages & super::output::COPY_USAGES;
        let _trace = blackbox_trace::scope("Start: swapchain");
        surface.configure(&device, &config);
    }

    let info = adapter.get_info();
    let cache = blackbox_gpu_passes::pipeline_cache::open(&device, &info, options.pipeline_cache_dir.as_deref());
    let mut renderer = assemble(
        Output::Window {
            surface,
            config,
            mailbox,
            wants_mailbox: false,
            #[cfg(all(windows, feature = "streamline", streamline_sdk))]
            dx12,
        },
        &adapter,
        device,
        queue,
        cache,
    );
    attach_dlss(&mut renderer, dlss);
    Ok(renderer)
}

pub(super) fn create_headless(size: (u32, u32), options: RendererOptions) -> Result<Renderer, RenderError> {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu_backends(options.backend);
    // Streamline needs presentation hooks every frame; an offscreen-only renderer cannot provide them.
    let instance = wgpu::Instance::new(desc);
    let adapter = request_adapter(&instance, None, &options)?;
    let (device, queue) = request_device(&adapter)?;
    let info = adapter.get_info();
    let cache = blackbox_gpu_passes::pipeline_cache::open(&device, &info, options.pipeline_cache_dir.as_deref());
    let output = Output::texture(&device, size);
    Ok(assemble(output, &adapter, device, queue, cache))
}

fn request_adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
    options: &RendererOptions,
) -> Result<wgpu::Adapter, RenderError> {
    let _trace = blackbox_trace::scope("Start: graphics adapter");
    pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: options.force_fallback_adapter,
        compatible_surface: surface,
        apply_limit_buckets: false,
    }))
    .map_err(|e| RenderError::NoAdapter { backend: options.backend, detail: e.to_string() })
}

fn request_device(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue), RenderError> {
    let _trace = blackbox_trace::scope("Start: graphics device");
    let info = adapter.get_info();
    log::info!("GPU: {} ({:?}, driver {})", info.name, info.backend, info.driver);
    let supports_bc = adapter.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC);
    let mut required_features =
        if supports_bc { wgpu::Features::TEXTURE_COMPRESSION_BC } else { wgpu::Features::empty() };
    if adapter.features().contains(super::timing::FEATURES) {
        required_features |= super::timing::FEATURES;
    }
    if adapter.features().contains(wgpu::Features::PIPELINE_CACHE) {
        required_features |= wgpu::Features::PIPELINE_CACHE;
    }
    // The FSR 3 upscaler stores its 16-bit intermediates in 16-bit formats where the adapter allows it.
    required_features |= adapter.features() & wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES;
    let mut limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
    limits.max_sampled_textures_per_shader_stage =
        adapter.limits().max_sampled_textures_per_shader_stage.min(SAMPLED_TEXTURES);
    // The shadow uniform buffer holds the local lights (55 KiB); every desktop driver binds at least 64 KiB.
    limits.max_uniform_buffer_binding_size = adapter.limits().max_uniform_buffer_binding_size.min(65_536);
    let possible = matches!(info.backend, wgpu::Backend::Vulkan | wgpu::Backend::Dx12)
        && adapter.limits().max_bind_groups >= 5
        && adapter.limits().max_sampled_textures_per_shader_stage >= RAY_SAMPLED_TEXTURES
        && adapter.limits().max_binding_array_elements_per_shader_stage >= super::ray_reflections::DETAIL_SLOTS
        && adapter.features().contains(super::ray_reflections::FEATURES);
    let rays = crate::ray_session::start(possible);
    if rays {
        required_features |= super::ray_reflections::FEATURES;
        if info.backend == wgpu::Backend::Vulkan {
            required_features |= adapter.features() & super::ray_reflections::GUIDE_FEATURE;
        }
        limits = limits.using_minimum_supported_acceleration_structure_values();
        limits.max_texture_array_layers = adapter.limits().max_texture_array_layers.min(2048);
        limits.max_bind_groups = 5;
        limits.max_binding_array_elements_per_shader_stage = super::ray_reflections::DETAIL_SLOTS;
        // The wet-road RT pass binds its scene's two textures beside the 20 of the normal material and receiver groups.
        limits.max_sampled_textures_per_shader_stage = RAY_SAMPLED_TEXTURES;
        log::info!("hardware ray queries enabled");
    }
    if adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::COMPUTE_SHADERS) {
        // The compute limits the optional AO pass and the FSR 3 upscaler need, as far as the adapter has them.
        // Retains the GL fallback, which asks for what it has and so reports no FSR 3.
        let have = adapter.limits();
        limits.max_compute_workgroup_storage_size = have.max_compute_workgroup_storage_size.min(256);
        let want = temporal_limits();
        limits.max_compute_workgroup_size_x = have.max_compute_workgroup_size_x.min(want.max_compute_workgroup_size_x);
        limits.max_compute_workgroup_size_y = have.max_compute_workgroup_size_y.min(want.max_compute_workgroup_size_y);
        limits.max_compute_workgroup_size_z = have.max_compute_workgroup_size_z.min(want.max_compute_workgroup_size_z);
        limits.max_compute_invocations_per_workgroup =
            have.max_compute_invocations_per_workgroup.min(want.max_compute_invocations_per_workgroup);
        limits.max_compute_workgroups_per_dimension = 65535;
        limits.max_storage_textures_per_shader_stage =
            have.max_storage_textures_per_shader_stage.min(want.max_storage_textures_per_shader_stage);
        limits.max_storage_buffers_per_shader_stage =
            have.max_storage_buffers_per_shader_stage.min(want.max_storage_buffers_per_shader_stage);
        limits.max_storage_buffer_binding_size =
            have.max_storage_buffer_binding_size.min(want.max_storage_buffer_binding_size);
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("blackbox-render device"),
        required_features,
        required_limits: limits,
        // Opt-in Vulkan prototype; wgpu's experimental API can contain driver/API bugs.
        experimental_features: super::ray_reflections::experimental_features(rays),
        ..Default::default()
    }))
    .map_err(|e| RenderError::Device(e.to_string()))?;
    super::errors::watch(&device);
    // Everything asked of a lost device fails without saying why; the reason comes only here.
    device.set_device_lost_callback(|reason, message| {
        if reason != wgpu::DeviceLostReason::Destroyed {
            log::error!("the graphics device was lost: {message}");
        }
    });
    Ok((device, queue))
}

/// Sampled textures per stage that the materials with their receiver groups need: more than wgpu's default of 16.
pub(super) const SAMPLED_TEXTURES: u32 = 21;
/// Sampled textures per stage the hardware ray paths need (the wet-road RT pass: `normal/ray_pass.rs`).
const RAY_SAMPLED_TEXTURES: u32 = 22;

/// The compute limits FSR 3 runs within: wgpu's defaults for storage bindings and a 256-thread workgroup (the
/// luma pyramid's reduction). The AO pass needs less of the same.
fn temporal_limits() -> wgpu::Limits {
    let mut limits = wgpu::Limits::downlevel_webgl2_defaults();
    limits.max_compute_workgroup_size_x = 256;
    limits.max_compute_workgroup_size_y = 8;
    limits.max_compute_workgroup_size_z = 1;
    limits.max_compute_invocations_per_workgroup = 256;
    limits.max_storage_textures_per_shader_stage = 4;
    limits.max_storage_buffers_per_shader_stage = 8;
    limits.max_storage_buffer_binding_size = wgpu::Limits::default().max_storage_buffer_binding_size;
    limits
}

/// Whether a device with `limits` can run the FSR 3 upscaler: its passes bind four storage textures and eight
/// storage buffers, and reduce in a workgroup of 256 threads.
fn supports_temporal(limits: &wgpu::Limits) -> bool {
    let need = temporal_limits();
    limits.max_storage_textures_per_shader_stage >= need.max_storage_textures_per_shader_stage
        && limits.max_storage_buffers_per_shader_stage >= need.max_storage_buffers_per_shader_stage
        && limits.max_compute_workgroup_size_x >= need.max_compute_workgroup_size_x
        && limits.max_compute_workgroup_size_y >= need.max_compute_workgroup_size_y
        && limits.max_compute_invocations_per_workgroup >= need.max_compute_invocations_per_workgroup
}

/// Build the renderer around a ready device and output.
fn assemble(
    output: Output,
    adapter: &wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    cache: Option<(wgpu::PipelineCache, std::path::PathBuf)>,
) -> Renderer {
    let _trace = blackbox_trace::scope("Start: renderer passes");
    let adapter_info = adapter.get_info();
    let (pipeline_cache, pipeline_cache_path) = cache.unzip();
    let supports_bc = device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC);
    let shared = resources::Shared::new(&device);
    // With nothing but the plain resolve in the chain the scene draws straight into the output, like
    // the UI; passes that need the offscreen image (see `refresh_targets`) switch it on later.
    let format = output.format();
    let hdr_format = targets::pick_color_format(adapter, format);
    let size = output.size();
    let plan = targets::plan_scene(&targets::SceneInputs {
        output: size,
        render: size,
        passes: false,
        hdr: false,
        motion_blur: false,
        temporal: false,
        surface_format: format,
        hdr_format,
    });
    let pipelines = pipelines::Pipelines::new(&device, plan.format, &shared, pipeline_cache.as_ref());
    let targets = targets::SceneTargets::new(&device, &plan);
    let post = post::PostChain::new(&device, pipeline_cache.as_ref());
    let instances = instances::InstanceBuffer::new(&device);
    let mut ui = super::ui::Ui::new(&device, pipeline_cache.as_ref());
    ui.use_format(&device, format);
    // The streaks and glows can take the sun's shadow: the receiver sits at group 1 of their pipelines.
    let receiver = crate::shadow_receiver_source("1");
    let effects = super::effects::Effects::with_shadows(
        &device,
        plan.format,
        &shared.bindings,
        pipeline_cache.as_ref(),
        Some(super::effects::ShadowReceiver { wgsl: &receiver, layout: &shared.glossy.material }),
    );

    let rain = blackbox_gpu_passes::RainPass::new(&device, plan.format, pipeline_cache.as_ref());
    let api = api_of(adapter_info.backend);
    let info = BackendInfo {
        renderer: "blackbox",
        api,
        adapter: adapter_info.name.clone(),
        driver: format!("{} {}", adapter_info.driver, adapter_info.driver_info).trim().to_owned(),
    };
    let mut caps = native_capabilities(
        api,
        supports_bc,
        hdr_format == targets::HDR_FORMAT,
        device.limits().max_compute_invocations_per_workgroup >= 64,
        // The scene is drawn in HDR, the upscaler writes Rgba16Float storage, and Vulkan or DirectX runs it.
        api != GraphicsApi::Gl && hdr_format == targets::HDR_FORMAT && supports_temporal(&device.limits()),
    );

    // FSR 4 takes the same HDR colour, depth and motion vectors as the FSR 3 port.
    #[cfg(windows)]
    let ffx = match caps.upscalers.contains(blackbox_gfx::Upscaler::Fsr3) {
        true => super::ffx::Runtime::load(&adapter_info, &device),
        false => None,
    };
    #[cfg(windows)]
    let anti_lag = super::antilag::AntiLag::new(&adapter_info, &device);
    #[cfg(windows)]
    {
        if ffx.is_some() {
            caps.upscalers.insert(blackbox_gfx::Upscaler::Fsr4);
        }
        caps.anti_lag = anti_lag.is_some();
    }
    if !adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::ANISOTROPIC_FILTERING) {
        caps.max_texture_anisotropy = 1;
    }
    caps.ray_tracing = crate::caps::ray_tracing(crate::ray_session());
    let timing = super::timing::Timing::new(&device, &queue);
    let display = super::display::Display::new(&output, adapter);
    let activity = super::activity::Monitor::new(matches!(output, Output::Window { .. }));
    let ray_reflections = super::ray_reflections::Scene::new(&device, &queue, &shared.bindings.globals);
    let mut renderer = Renderer {
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        dlss: None,
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        presentation: Default::default(),
        adapter: adapter.clone(),
        display,
        output,
        device,
        queue,
        adapter_info,
        supports_bc,
        info,
        caps,
        graphics: GraphicsSettings::default(),
        captures: capture::Captures::default(),
        view_capture: None,
        targets,
        hdr_format,
        post,
        reflections: None,
        pending_reflections: None,
        projected: None,
        planar_receivers: Vec::new(),
        surface_water: Default::default(),
        experiments: Default::default(),
        road_looks: Default::default(),
        sheltered_roads: Vec::new(),
        rain_roofs: Vec::new(),
        experiment_stats: blackbox_gfx::ExperimentStats { supported: api != GraphicsApi::Gl, ..Default::default() },
        shadows: None,
        local_shadows: None,
        underbody_lights: Vec::new(),
        local_lights: Vec::new(),
        light_runs: Default::default(),
        fog_view: Some(blackbox_gpu_passes::FogView::Main),
        night_blend: None,
        smaa: None,
        shadow_casters: None,
        ao: None,
        effect_motion: None,
        contact: None,
        ray_shadows: None,
        bounce: None,
        cascade_resolve: None,
        lamp_glare: Default::default(),
        sun_glare: None,
        sun_glare_state: None,
        surfaces: None,
        resting_surfaces: None,
        reuse_prepass_depth: true,
        timing,
        performance: Default::default(),
        activity,
        render_scale: DEFAULT_RENDER_SCALE,
        upscale: Default::default(),
        temporal: Default::default(),
        #[cfg(windows)]
        ffx,
        #[cfg(windows)]
        regeneration: Default::default(),
        #[cfg(windows)]
        anti_lag,
        shared,
        pipelines,
        builder: Default::default(),
        textures: Slots::new(),
        texture_views: Default::default(),
        texture_scrolls: Default::default(),
        texture_params: Default::default(),
        meshes: Slots::new(),
        instances,
        effects,
        rain,
        glossy: None,
        sky: None,
        normal: None,
        ray_reflections,
        window: None,
        translucent: Default::default(),
        ui,
        redirects: Default::default(),
        draw_list: Default::default(),
        pipeline_cache,
        pipeline_cache_path,
        pipeline_cache_save: None,
        frames: 0,
        prewarmed: None,
        screen_control_off: true,
        queued_captures: Default::default(),
        surface_missed: false,
        spare_output: None,
        reuse: Default::default(),
    };
    let white = [255u8; 4];
    renderer.create_texture(&TextureDesc {
        label: "white",
        width: 1,
        height: 1,
        format: PixelFormat::Rgba8,
        mips: vec![&white],
    });
    renderer
}

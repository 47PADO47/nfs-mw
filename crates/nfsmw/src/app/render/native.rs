//! The native Black Box renderer (`blackbox-render`): the only place the app names that crate.

use bevy_window::RawHandleWrapper;
use bevy_winit::DisplayHandleWrapper;
use blackbox_gfx::RenderBackend;
use blackbox_render::{Renderer, RendererOptions};

use crate::settings::Settings;

/// Create the native renderer for the window behind `raw`, `size` pixels large.
#[allow(unsafe_code)]
pub fn create(
    raw: &RawHandleWrapper,
    size: (u32, u32),
    display: &DisplayHandleWrapper,
    settings: &Settings,
) -> anyhow::Result<Box<dyn RenderBackend>> {
    // Only the Vulkan backend keeps a pipeline cache. It is derived data in the per-user cache folder, never shipped.
    let options = RendererOptions {
        backend: settings.backend,
        vsync: settings.vsync,
        pipeline_cache_dir: game_install::cache_dir(&nfsmw_data::game::SPEC).map(|dir| dir.join("pipelines")),
        ..RendererOptions::default()
    };
    blackbox_render::want_rays(settings.ray_tracing != crate::settings::RayTracingLevel::Off);
    // SAFETY: this runs in a system that takes `NonSendMut`, so it is on the main thread, which is
    // what `get_handle` requires.
    let handle = unsafe { raw.get_handle() };
    let mut renderer = Renderer::new(handle, size, display.0.clone(), options)?;
    // How many frames the swapchain queues ahead; the default of 2 is what the surface starts with.
    renderer.set_max_frame_latency(settings.swapchain.frame_latency);
    // Without vsync the surface starts in the platform's own mode (Immediate where offered); Mailbox is opt-in.
    renderer.set_mailbox(settings.swapchain.present_mode == crate::settings::PresentMode::Mailbox);
    crate::scenes::world::texture_stream::set_enabled(renderer.resizes_textures());
    Ok(Box::new(renderer))
}

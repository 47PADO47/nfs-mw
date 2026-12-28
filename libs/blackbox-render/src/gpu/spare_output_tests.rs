//! GPU checks of the image frames are drawn into while the display is off.

use super::*;
use crate::gpu::test_support;

fn config(width: u32, height: u32) -> wgpu::SurfaceConfiguration {
    wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST,
        format: wgpu::TextureFormat::Bgra8Unorm,
        width,
        height,
        present_mode: wgpu::PresentMode::AutoVsync,
        desired_maximum_frame_latency: 2,
        alpha_mode: wgpu::CompositeAlphaMode::Auto,
        view_formats: Vec::new(),
        color_space: Default::default(),
    }
}

#[test]
#[ignore = "needs a GPU"]
fn a_spare_matches_its_window_and_keeps_the_refresh_rate() {
    let _gpu = test_support::serial();
    let Some(mut renderer) = test_support::headless((64, 36)) else { return };
    assert!(renderer.spare_view().is_none(), "a headless output has its own image");

    let mut spare = SpareOutput::new(&renderer.device, &renderer.queue, &config(64, 36));
    assert!(spare.fits(&config(64, 36)));
    assert!(!spare.fits(&config(32, 36)), "a resized window needs another image");
    assert!(!spare.fits(&wgpu::SurfaceConfiguration { format: wgpu::TextureFormat::Rgba8Unorm, ..config(64, 36) }));

    let start = Instant::now();
    for _ in 0..3 {
        spare.pace(&renderer.device, &renderer.queue, true);
    }
    assert!(start.elapsed() >= SYNCED_FRAME * 2, "vertical sync holds frames back without a display");
}

//! Frames drawn while the display is off. They go into an image nothing presents, so everything that builds up over
//! frames (temporal histories, streaming, lighting) carries on, screenshots included, without the presentation engine.

use super::output::Output;
use super::{Renderer, display_power};
use std::time::{Duration, Instant};

/// How long a frame lasts with vertical sync on, which no display gives now.
const SYNCED_FRAME: Duration = Duration::from_micros(16_667);

/// The image, and what keeps frames from piling up on the GPU now that no swapchain holds them back.
pub(super) struct SpareOutput {
    texture: wgpu::Texture,
    /// All work submitted before the last frame drawn here.
    earlier: wgpu::SubmissionIndex,
    started: Instant,
}

impl SpareOutput {
    /// A spare for the window image `config` describes. It takes the same usages, for the passes that copy the image.
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, config: &wgpu::SurfaceConfiguration) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("spare output"),
            size: wgpu::Extent3d { width: config.width, height: config.height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: config.format,
            usage: config.usage,
            view_formats: &config.view_formats,
        });
        Self { texture, earlier: queue.submit([]), started: Instant::now() }
    }

    fn fits(&self, config: &wgpu::SurfaceConfiguration) -> bool {
        self.texture.width() == config.width
            && self.texture.height() == config.height
            && self.texture.format() == config.format
            && self.texture.usage() == config.usage
    }

    /// Wait as a swapchain would: for the frame before the last one, and for the refresh with vertical sync.
    fn pace(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, synced: bool) {
        let earlier = std::mem::replace(&mut self.earlier, queue.submit([]));
        let _ = device.poll(wgpu::PollType::Wait { submission_index: Some(earlier), timeout: None });
        if synced {
            std::thread::sleep(SYNCED_FRAME.saturating_sub(self.started.elapsed()));
        }
        self.started = Instant::now();
    }
}

impl Renderer {
    /// The image for this frame while the display is off; `None` when it is on, or for an output that wgpu does not
    /// present. The spare goes once the display is back.
    pub(super) fn spare_view(&mut self) -> Option<wgpu::TextureView> {
        // The display went off after this frame was announced to frame generation, which wants it presented.
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if self.presentation.status.generation_active {
            return None;
        }
        let config = match &self.output {
            #[cfg(all(windows, feature = "streamline", streamline_sdk))]
            Output::Window { dx12: Some(_), .. } => return None,
            Output::Window { config, .. } if display_power::asleep() => config,
            _ => {
                self.spare_output = None;
                return None;
            }
        };
        let synced = matches!(config.present_mode, wgpu::PresentMode::AutoVsync | wgpu::PresentMode::Fifo);
        let mut spare = match self.spare_output.take().filter(|spare| spare.fits(config)) {
            Some(spare) => spare,
            None => {
                blackbox_trace::global().note("Surface acquisition outcome", "spare image; the display is off");
                SpareOutput::new(&self.device, &self.queue, config)
            }
        };
        spare.pace(&self.device, &self.queue, synced);
        let view = spare.texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.spare_output = Some(spare);
        Some(view)
    }
}

#[cfg(test)]
#[path = "spare_output_tests.rs"]
mod tests;

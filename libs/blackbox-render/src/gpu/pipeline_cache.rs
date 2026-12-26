//! When the native renderer saves its Vulkan pipeline cache. The cache, its file and the way the file is written are
//! shared with the other renderers built on the same passes (`blackbox_gpu_passes::pipeline_cache`); this module only
//! decides when to save.
//!
//! The file lives in the directory `RendererOptions::pipeline_cache_dir` names. It is derived data: delete it at any
//! time.

use super::Renderer;

/// Frames after which the cache is saved. By then the pipelines of the first scenes exist, and a later crash
/// still keeps them.
const WARM_UP_FRAMES: u32 = 300;

impl Renderer {
    /// Save the pipeline cache to its file now, after a save that still runs. Does nothing without a cache, which needs a
    /// `pipeline_cache_dir` in the options and the Vulkan backend. The renderer also saves it after its first
    /// frames and when it is dropped, and a build of many pipelines is saved while it runs.
    pub fn save_pipeline_cache(&mut self) {
        if let Some(saving) = self.pipeline_cache_save.take() {
            let _ = saving.join();
        }
        let (Some(cache), Some(path)) = (&self.pipeline_cache, &self.pipeline_cache_path) else {
            return;
        };
        blackbox_gpu_passes::pipeline_cache::save(cache, path);
    }

    /// Count a drawn frame, and save the pipeline cache once the first frames have built their pipelines, off the
    /// frame thread.
    pub(super) fn count_frame(&mut self) {
        self.frames = self.frames.saturating_add(1);
        if self.frames != WARM_UP_FRAMES {
            return;
        }
        let (Some(cache), Some(path)) = (&self.pipeline_cache, &self.pipeline_cache_path) else {
            return;
        };
        self.pipeline_cache_save = blackbox_gpu_passes::pipeline_cache::save_in_background(cache, path);
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        self.save_pipeline_cache();
        if let Some(path) = &self.pipeline_cache_path {
            blackbox_gpu_passes::pipeline_cache::close(path);
        }
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if self.dlss.is_some() {
            let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
            self.presentation.suspend(&self.device);
            self.post.set_temporal(None);
            self.dlss.take();
        }
    }
}

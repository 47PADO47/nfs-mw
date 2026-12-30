//! Frame pacing: Reflex through Streamline on NVIDIA cards, Anti-Lag 2 on Radeon cards.

use super::Renderer;

impl Renderer {
    pub(super) fn begin_latency(&mut self, settings: blackbox_gfx::LatencySettings) -> bool {
        #[cfg(windows)]
        self.anti_lag.iter_mut().for_each(|anti_lag| anti_lag.frame(settings));
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if self.dlss.is_some() {
            let output_changed = (self.presentation.request.generated_frames > 0) != (settings.generated_frames > 0);
            let pacing = self.presentation.begin(settings);
            if output_changed {
                self.refresh_display(true);
            }
            return pacing;
        }
        let _ = settings;
        false
    }
    pub(super) fn latency_simulated(&mut self) {
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if self.dlss.is_some() {
            self.presentation.render_start();
        }
    }
    pub(super) fn latency_input_read(&mut self) {
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if self.dlss.is_some() {
            self.presentation.marker(7);
        }
    }
    pub(super) fn current_latency(&self) -> blackbox_gfx::LatencyStatus {
        #[cfg(all(windows, feature = "streamline", streamline_sdk))]
        if self.dlss.is_some() {
            return self.presentation.status;
        }
        blackbox_gfx::LatencyStatus { note: self.latency_note(), ..Default::default() }
    }

    /// What shortens the latency now, for the reports of the game.
    fn latency_note(&self) -> &'static str {
        #[cfg(windows)]
        if self.anti_lag.as_ref().is_some_and(|anti_lag| anti_lag.on) {
            return "AMD Anti-Lag 2 is on";
        }
        ""
    }
}

//! The side of a row that depends on the running renderer: whether it is live, what it reads and how it steps over
//! the values the renderer cannot run.

use blackbox_gfx::Capabilities;

use super::{MAX_VALUES, PlayerRow, Setting};
use crate::frontend::graphics_options::GraphicsSetting;
use crate::frontend::needs::{Need, Running, unless};
use crate::frontend::post_options::PostSetting;
use crate::frontend::renderer_options::RendererSetting;
use crate::settings::availability;
use crate::settings::{Partial, Settings, UiStyle, UpscaleMode};

impl Setting {
    /// Whether the other settings leave the row free.
    #[cfg(test)]
    pub fn enabled(self, s: &Settings) -> bool {
        self.missing_in(s).is_none()
    }

    /// What the row still needs of the other settings before it can be changed. What it needs of the PC, and all about
    /// the rows of `graphics_page.rs`, is in [`missing`](Self::missing).
    fn missing_in(self, s: &Settings) -> Option<Need> {
        let there = match self {
            // With vsync on the display paces the frames, so the limiter is greyed out.
            Setting::MaxFps | Setting::Renderer(RendererSetting::FrameGeneration) => {
                return unless(!s.vsync, Need::NoVsync);
            }
            Setting::Graphics(setting) => return setting.missing(s),
            Setting::Post(PostSetting::Aa) => {
                return unless(!s.upscaler.upscaler().is_temporal(), Need::PlainUpscaler);
            }
            Setting::SmokeQuality | Setting::SmokeColorMode => return unless(s.tire_smoke, Need::TireSmoke),
            Setting::SmokeColor => {
                let coloured = s.smoke_color_mode != crate::settings::SmokeColorMode::Off;
                return unless(s.tire_smoke, Need::TireSmoke).or_else(|| unless(coloured, Need::SmokeColorMode));
            }
            Setting::RenderScale => {
                let spatial = matches!(s.upscaler, UpscaleMode::Bilinear | UpscaleMode::Fsr1);
                return unless(spatial, Need::SpatialUpscaler);
            }
            // The upscalers that sharpen: FSR 1 (its RCAS pass) and FSR 3 (the RCAS of its own pipeline).
            Setting::UpscaleSharpness => {
                return unless(
                    matches!(s.upscaler, UpscaleMode::Fsr1 | UpscaleMode::Fsr3 | UpscaleMode::Fsr4),
                    Need::Fsr,
                );
            }
            Setting::Renderer(RendererSetting::UpscaleQuality) => {
                return unless(s.upscaler.upscaler().is_temporal(), Need::TemporalUpscaler);
            }
            Setting::ForgetMusic => crate::audio::music_library::folder().is_some(),
            Setting::EnhancedExhaust => s.exhaust_flames,
            Setting::Autosave => crate::career::CareerHandle::shared().is_loaded(),
            Setting::Custom(row) => crate::frontend::custom_race::options::enabled(row),
            // The time played and the join invite are part of the Discord presence, so they are dimmed while that is off.
            Setting::DiscordTimePlayed | Setting::DiscordJoin => s.discord,
            // The kinds of game moment are dimmed while the Game Moment Camera is off.
            Setting::GameMoment(_) => s.game_moments.camera,
            Setting::Player(PlayerRow::RaceInformation | PlayerRow::Leaderboard) if s.ui_style == UiStyle::Custom => {
                s.hud_options.race_info
            }
            Setting::CustomHud(setting) => setting.enabled(s),
            _ => true,
        };
        unless(there, Need::Other)
    }

    /// Whether the row can be changed on the renderer that runs. A disabled one shows its value, dimmed, and can still be
    /// selected.
    pub fn enabled_in(self, s: &Settings, caps: &Capabilities) -> bool {
        self.missing(s, &Running::now(caps)).is_none()
    }

    /// What the row still needs before it can be changed: the one rule for the menu and the graphics panel (F8).
    /// Dependency checks use the running renderer's values, keeping stored preferences intact.
    pub fn missing(self, s: &Settings, running: &Running) -> Option<Need> {
        let caps = &running.caps;
        match self {
            Setting::Page(page) => page.missing(&s.with_upscaler(caps), running),
            // Even a temporal request falling back to FSR 1 takes its size from Upscale Quality.
            Setting::RenderScale | Setting::Renderer(RendererSetting::UpscaleQuality) => {
                self.missing_in(&s.with_upscaler(caps))
            }
            Setting::Renderer(RendererSetting::RayTracing) => unless(caps.ray_tracing.is_available(), Need::RayCard),
            Setting::Renderer(RendererSetting::FrameGeneration) => {
                unless(caps.frame_generation, Need::GenerationCard).or_else(|| self.missing_in(s))
            }
            _ => self.missing_in(&s.effective(caps)),
        }
    }

    /// The config key of a setting a renderer may not be able to run.
    fn key(self) -> Option<&'static str> {
        match self {
            Setting::Graphics(GraphicsSetting::VisualTreatment) => Some("visual_treatment"),
            Setting::Graphics(GraphicsSetting::Reflections) => Some("reflections"),
            Setting::Graphics(GraphicsSetting::TextureFiltering) => Some("texture_filtering"),
            Setting::Graphics(GraphicsSetting::Shadows) => Some("shadows"),
            Setting::Graphics(GraphicsSetting::AmbientOcclusion) => Some("ao"),
            Setting::Upscaler => Some("upscaler"),
            Setting::Post(PostSetting::Aa) => Some("post_aa"),
            Setting::Renderer(RendererSetting::RayTracing) => Some("ray_tracing"),
            _ => None,
        }
    }

    /// Whether the renderer can run the setting's current value.
    pub fn offered(self, s: &Settings, caps: &Capabilities) -> bool {
        if self == Setting::Graphics(GraphicsSetting::Shadows)
            && caps.renderer == "blackbox"
            && caps.api != blackbox_gfx::GraphicsApi::Gl
        {
            return true;
        }
        self.key().is_none_or(|key| availability::is_offered(key, s, caps))
    }

    /// [`step`](Self::step), skipping the values the renderer cannot run, so a toggle only cycles through what
    /// works. A stored value the renderer cannot run (set for another renderer) moves to the next one it can.
    pub fn advance(self, s: &mut Settings, changed: &mut Partial, forward: bool, caps: &Capabilities) -> bool {
        self.advance_on(s, changed, forward, &Running::now(caps))
    }

    pub(in crate::frontend) fn advance_on(
        self,
        s: &mut Settings,
        changed: &mut Partial,
        forward: bool,
        running: &Running,
    ) -> bool {
        if self.missing(s, running).is_some() {
            return false;
        }
        let caps = &running.caps;
        let before = *s;
        for _ in 0..MAX_VALUES {
            self.step_value(s, changed, forward);
            if s.settle_preset() {
                changed.graphics_preset = Some(crate::settings::GraphicsPreset::Custom);
            }
            if self.offered(s, caps) {
                break;
            }
        }
        before != *s
    }
}

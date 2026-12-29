//! The rows of the Video pages that stand for one value inside a quality choice or beside it: what is traced with rays,
//! Ray Reconstruction, sun shafts, how far scenery is drawn. The same values have a row in the F8 panel.

use blackbox_gfx::{BounceLightMode, Capabilities, Denoiser, RtSupport, Upscaler};
use blackbox_render::RaySession;

use super::graphics_page::{nudge, percent};
use super::ids::{LABEL_OFF, LABEL_ON};
use super::needs::{Need, Running, unless};
use super::options::{Data, message};
use super::post_options::pick;
use crate::i18n::t;
use crate::settings::appearance::colour::Look;
use crate::settings::detail::DrawDistance;
use crate::settings::{GraphicsQuality, Partial, RayTracingLevel, RoadReflections, Settings, UpscaleMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    RayReconstruction,
    RayReflections,
    RayShadows,
    BounceLight,
    RayTextures,
    DrawDistance,
    SoftShadows,
    ContactShadows,
    WetRoads,
    RoadReflections,
    SunShafts,
    LitFog,
    HighlightRollOff,
}

/// Whether rays are traced now, or will be after the restart that was asked for.
fn traced(s: &Settings, session: RaySession) -> bool {
    match session {
        RaySession::Unsupported => false,
        RaySession::Off => s.ray_tracing != RayTracingLevel::Off,
        RaySession::On => true,
    }
}

pub(crate) fn bounce_name(mode: &BounceLightMode) -> String {
    match mode {
        BounceLightMode::Off => t!("options-off"),
        BounceLightMode::Performance => t!("options-bounce-performance"),
        BounceLightMode::Quality => t!("options-bounce-quality"),
    }
}

impl Switch {
    pub fn title(self) -> &'static str {
        match self {
            Self::RayReconstruction => "options-ray-reconstruction",
            Self::RayReflections => "options-ray-reflections",
            Self::RayShadows => "options-ray-shadows",
            Self::BounceLight => "options-bounce-light",
            Self::RayTextures => "options-ray-textures",
            Self::DrawDistance => "options-draw-distance",
            Self::SoftShadows => "options-soft-shadows",
            Self::ContactShadows => "options-contact-shadows",
            Self::WetRoads => "options-wet-roads",
            Self::RoadReflections => "options-road-reflections",
            Self::SunShafts => "options-sun-shafts",
            Self::LitFog => "options-lit-fog",
            Self::HighlightRollOff => "options-highlight-roll-off",
        }
    }

    /// Whether the running renderer and the PC have this.
    pub fn shown(self, caps: &Capabilities) -> bool {
        let native = caps.renderer == "blackbox";
        match self {
            Self::DrawDistance => true,
            Self::HighlightRollOff => native && caps.scene_treatment,
            Self::RayReconstruction => {
                let reconstructs = RtSupport::Available { denoiser: Some(Denoiser::DlssRr) };
                native && caps.upscalers.contains(Upscaler::Dlss) && caps.ray_tracing == reconstructs
            }
            Self::RayReflections | Self::RayShadows | Self::BounceLight | Self::RayTextures => {
                native && caps.ray_tracing.is_available()
            }
            Self::WetRoads | Self::RoadReflections => native && caps.projected_reflections,
            Self::SoftShadows | Self::ContactShadows | Self::SunShafts | Self::LitFog => native,
        }
    }

    /// What it still needs. `s` has the upscaler that runs in it, not Auto.
    pub fn missing(self, s: &Settings, running: &Running) -> Option<Need> {
        let light = &s.appearance.lighting;
        let rays = unless(traced(s, running.rays), Need::Rays);
        let enhanced = unless(s.has_levels(), Need::EnhancedStyle);
        match self {
            Self::RayReconstruction => unless(self.shown(&running.caps), Need::ReconstructionCard)
                .or_else(|| unless(s.upscaler == UpscaleMode::Dlss, Need::Dlss))
                .or(rays)
                .or_else(|| unless(light.ray_sun_shadows, Need::RayShadows)),
            Self::RayReflections | Self::RayShadows | Self::BounceLight => rays,
            Self::RayTextures => {
                rays.or_else(|| unless(light.ray_car_reflections || light.ray_road_reflections, Need::RayReflections))
            }
            Self::DrawDistance => None,
            Self::HighlightRollOff => enhanced
                .or_else(|| unless(matches!(s.colour_look(), Look::Original | Look::Subtle), Need::VisualTreatment))
                .or_else(|| unless(!running.hdr_output, Need::NoHdr)),
            Self::SoftShadows | Self::SunShafts => {
                enhanced.or_else(|| unless(light.sun_shadows && light.shadow_projection.is_none(), Need::SunShadows))
            }
            Self::ContactShadows | Self::LitFog => enhanced,
            Self::WetRoads | Self::RoadReflections => {
                unless(self.shown(&running.caps) && light.original_world_materials, Need::RoadMaterials)
            }
        }
    }

    /// The value of a row that is on or off.
    fn is_on(self, s: &Settings) -> bool {
        let light = &s.appearance.lighting;
        match self {
            Self::RayReconstruction => s.appearance.ray_reconstruction.enabled,
            Self::RayReflections => light.ray_car_reflections || light.ray_road_reflections,
            Self::RayShadows => light.ray_sun_shadows,
            Self::BounceLight => light.bounce_light.enabled(),
            Self::SoftShadows => light.soft_shadows,
            Self::ContactShadows => light.contact_shadows,
            Self::WetRoads => light.enhanced_wet_surfaces,
            Self::RoadReflections => s.road_reflections != RoadReflections::Off,
            Self::SunShafts => light.sun_shafts,
            Self::HighlightRollOff => s.appearance.colour.highlight_roll_off,
            Self::RayTextures | Self::DrawDistance | Self::LitFog => true,
        }
    }

    pub fn data(self, s: &Settings) -> Data {
        match self {
            Self::BounceLight => match s.appearance.lighting.bounce_light {
                BounceLightMode::Off => Data::Label(LABEL_OFF),
                mode => Data::Text(bounce_name(&mode)),
            },
            Self::RayTextures => {
                let at = s.appearance.lighting.ray_texture_quality as usize;
                Data::Text(GraphicsQuality::ALL[at.min(GraphicsQuality::ALL.len() - 1)].label())
            }
            Self::LitFog => percent(s.appearance.lighting.local_light_fog),
            Self::DrawDistance => match s.detail.draw_distance() {
                None => message("options-custom"),
                Some(DrawDistance::Full) => message("options-draw-full"),
                Some(DrawDistance::Range(range)) => Data::Text(range.label().to_owned()),
            },
            _ => Data::Label(match self.is_on(s) {
                true => LABEL_ON,
                false => LABEL_OFF,
            }),
        }
    }

    /// Moves to the next (or previous) value and records it.
    pub fn step(self, s: &mut Settings, changed: &mut Partial, forward: bool) {
        let on = !self.is_on(s);
        let light = &mut s.appearance.lighting;
        match self {
            Self::RayReconstruction => s.appearance.ray_reconstruction.enabled = on,
            Self::RayReflections => {
                light.ray_car_reflections = on;
                light.ray_road_reflections = on;
            }
            Self::RayShadows => light.ray_sun_shadows = on,
            Self::BounceLight => light.bounce_light = pick(&BounceLightMode::ALL, light.bounce_light, forward),
            Self::RayTextures => {
                light.ray_texture_quality = pick(&[0, 1, 2, 3], light.ray_texture_quality, forward);
            }
            Self::SoftShadows => light.soft_shadows = on,
            Self::ContactShadows => light.contact_shadows = on,
            Self::WetRoads => light.enhanced_wet_surfaces = on,
            Self::SunShafts => light.sun_shafts = on,
            Self::HighlightRollOff => s.appearance.colour.highlight_roll_off = on,
            Self::LitFog => light.local_light_fog = nudge(light.local_light_fog, 0.25, forward, (0.0, 2.0)),
            Self::RoadReflections => {
                s.road_reflections = RoadReflections::switched(on, light.enhanced_wet_surfaces);
                changed.road_reflections = Some(s.road_reflections);
                return;
            }
            Self::DrawDistance => {
                let now = s.detail.draw_distance().unwrap_or(DrawDistance::Full);
                s.detail.set_draw_distance(pick(&DrawDistance::ALL, now, forward));
                changed.detail = Some(s.detail);
                return;
            }
        }
        changed.appearance = Some(s.appearance);
        let rays = matches!(self, Self::RayReflections | Self::RayShadows | Self::BounceLight);
        // A launcher can start a session with rays while the setting is off: what is switched on has to last.
        if rays && self.is_on(s) && s.ray_tracing == RayTracingLevel::Off {
            s.ray_tracing = RayTracingLevel::High;
            changed.ray_tracing = Some(s.ray_tracing);
        }
    }
}

#[cfg(test)]
#[path = "graphics_switches_tests.rs"]
mod tests;

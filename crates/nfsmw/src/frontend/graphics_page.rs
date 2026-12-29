//! The rows of the Video page and its Advanced page that stand for more than one setting (docs/graphics-menu.md): the
//! quality choices, ray tracing, and the matters of taste. The single values behind them are on the developer pages of the
//! F8 panel.

use std::sync::Mutex;

use blackbox_gfx::{Capabilities, ReflexMode};
use blackbox_render::RaySession;

use super::graphics_options::GraphicsSetting;
use super::graphics_switches::Switch;
use super::ids::{LABEL_OFF, LABEL_ON};
use super::needs::{Need, Running, unless};
use super::options::{Data, Title, message};
use super::post_options::pick;
use crate::i18n::t;
use crate::settings::appearance::colour::Look;
use crate::settings::appearance::{DlssModel, display::DisplayMode};
use crate::settings::levels::{Group, Level, RayMode};
use crate::settings::{
    BlurStyle, GraphicsQuality as Quality, Monitor, Partial, Resolution, Settings, UpscaleMode, VisualStyle, WindowMode,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageSetting {
    /// The Original PC look or the Enhanced one.
    Look,
    Level(Group),
    RayTracing,
    MotionBlur,
    MotionBlurStrength,
    NightBrightness,
    Colours,
    ColourStrength,
    Bloom,
    Vignette,
    Wear,
    RainOnLens,
    TailTrails,
    Resolution,
    Monitor,
    Reflex,
    DlssModel,
    HdrBrightness,
    /// One value of its own (`graphics_switches.rs`).
    Switch(Switch),
    /// Opens the F8 panel.
    AllSettings,
}

/// The output sizes the row steps through, beside the monitor's own.
const SIZES: [(u32, u32); 7] =
    [(1280, 720), (1600, 900), (1920, 1080), (2560, 1440), (3440, 1440), (3840, 2160), (5120, 1440)];
/// The Enhanced look as the player tuned it, while the Original PC look is on: switching back brings it back.
static TUNED: Mutex<Option<Settings>> = Mutex::new(None);

/// `value` a step of `by` up or down, on whole steps and between the ends. A value past an end can only come back.
pub(super) fn nudge(value: f32, by: f32, forward: bool, (low, high): (f32, f32)) -> f32 {
    let step = match forward {
        true => 1.0,
        false => -1.0,
    };
    let next = ((value / by).round() + step) * by;
    ((next * 1000.0).round() / 1000.0).clamp(low, high.max(if forward { value } else { high }))
}

pub(super) fn percent(share: f32) -> Data {
    match (share * 100.0).round() as i64 {
        0 => Data::Label(LABEL_OFF),
        share => Data::Text(crate::i18n::fmt::percent(share)),
    }
}

impl PageSetting {
    pub fn title(self) -> Title {
        Title::Key(match self {
            Self::Look => "options-visual-style",
            Self::Level(group) => match group {
                Group::Shadows => "options-shadow-quality",
                Group::Reflections => "options-reflection-quality",
                Group::Lamps => "options-lamp-quality",
                Group::Surface => "options-surface-quality",
                Group::Ambient => "options-ambient-occlusion",
                Group::World => "options-world-quality",
                Group::Car => "options-car-quality",
                Group::Effects => "options-smoke-quality",
            },
            Self::RayTracing => "options-ray-tracing",
            Self::MotionBlur => "options-motion-blur",
            Self::MotionBlurStrength => "options-motion-blur-strength",
            Self::NightBrightness => "options-night-brightness",
            Self::Colours => return GraphicsSetting::VisualTreatment.title(),
            Self::ColourStrength => "options-treatment-strength",
            Self::Bloom => "options-bloom",
            Self::Vignette => "options-vignette",
            Self::Wear => "options-surface-wear",
            Self::RainOnLens => "options-rain-on-lens",
            Self::TailTrails => "options-tail-trails",
            Self::Resolution => "options-resolution",
            Self::Monitor => "options-monitor",
            Self::Reflex => "options-reflex",
            Self::DlssModel => "options-dlss-model",
            Self::HdrBrightness => "options-hdr-brightness",
            Self::Switch(switch) => switch.title(),
            Self::AllSettings => "options-all-graphics",
        })
    }

    /// The row that does the job of a quality choice where the choices do not apply (Bevy, the Original PC look).
    fn plain(group: Group) -> Option<GraphicsSetting> {
        match group {
            Group::Shadows => Some(GraphicsSetting::ShadowPreset),
            Group::Reflections => Some(GraphicsSetting::ReflectionPreset),
            Group::Ambient => Some(GraphicsSetting::AmbientOcclusion),
            Group::World => Some(GraphicsSetting::WorldDetail),
            Group::Car => Some(GraphicsSetting::CarGeometry),
            Group::Lamps | Group::Surface | Group::Effects => None,
        }
    }

    /// Whether the running renderer has this row.
    pub fn shown(self, caps: &Capabilities) -> bool {
        let native = caps.renderer == "blackbox";
        match self {
            Self::Level(group) => Self::plain(group).map_or(native, |row| row.shown(caps)),
            Self::Look | Self::NightBrightness | Self::Bloom | Self::Wear => native,
            Self::Colours | Self::ColourStrength => caps.scene_treatment,
            Self::DlssModel => caps.upscalers.contains(blackbox_gfx::Upscaler::Dlss),
            Self::Switch(switch) => switch.shown(caps),
            _ => true,
        }
    }

    /// What the row still needs before it can be changed. `s` has the upscaler that runs in it, not Auto.
    pub fn missing(self, s: &Settings, running: &Running) -> Option<Need> {
        match self {
            Self::Level(group) if !s.has_levels() => {
                Self::plain(group).map_or(Some(Need::EnhancedStyle), |row| row.missing(s))
            }
            Self::RayTracing => unless(running.rays != RaySession::Unsupported, Need::RayCard),
            Self::NightBrightness => unless(s.has_levels() && s.appearance.lighting.full_day_night, Need::DayAndNight),
            Self::Bloom | Self::Wear => unless(s.has_levels(), Need::EnhancedStyle),
            Self::ColourStrength => unless(s.colour_strength().is_some(), Need::TreatmentWithStrength),
            Self::MotionBlurStrength => unless(s.motion_blur, Need::MotionBlur),
            Self::Resolution => unless(s.window_mode != WindowMode::Borderless, Need::OwnWindowSize),
            Self::DlssModel => unless(s.upscaler == UpscaleMode::Dlss, Need::Dlss),
            Self::Reflex => unless(running.caps.reflex || running.caps.anti_lag, Need::LowLatency)
                .or_else(|| unless(s.frame_generation.0 == 0, Need::NoGeneration)),
            Self::HdrBrightness => unless(running.hdr, Need::HdrScreen)
                .or_else(|| unless(s.appearance.display.mode != DisplayMode::Off, Need::Hdr)),
            Self::Switch(switch) => switch.missing(s, running),
            _ => None,
        }
    }

    pub fn data(self, s: &Settings) -> Data {
        let look = &s.appearance;
        match self {
            Self::Look => message(match look.style {
                VisualStyle::OriginalPc => "options-original-pc",
                _ => "options-enhanced",
            }),
            Self::Level(group) => level(group, s),
            Self::RayTracing => rays(s, blackbox_render::ray_session()),
            Self::MotionBlur => match s.blur_style() {
                BlurStyle::Off => Data::Label(LABEL_OFF),
                BlurStyle::Original => message("options-original"),
                BlurStyle::Modern => message("options-blur-modern"),
            },
            Self::MotionBlurStrength => percent(s.blur_strength()),
            Self::NightBrightness => s.night_brightness().map_or_else(|| message("options-custom"), percent),
            Self::Colours => message(match s.colour_look() {
                Look::Original => "options-original",
                Look::Subtle => "options-look-subtle",
                Look::Untouched => "options-look-untouched",
                Look::Natural => "options-look-natural",
                Look::Modern => "options-look-modern",
                Look::Film => "options-look-film",
            }),
            Self::ColourStrength => percent(s.colour_strength().unwrap_or_default()),
            Self::Bloom => percent(look.optics.physical_bloom),
            Self::Vignette => percent(look.vignette),
            Self::Wear => percent(look.lighting.surface_wear),
            Self::RainOnLens => percent(s.rain_droplet_scale),
            Self::TailTrails => Data::Label(match s.tail_trail_style.enabled {
                true => LABEL_ON,
                false => LABEL_OFF,
            }),
            Self::Resolution => match s.resolution {
                Resolution::Native => message("options-resolution-native"),
                Resolution::Pixels { width, height } => Data::Text(format!("{width} × {height}")),
            },
            Self::Monitor => match s.monitor {
                Monitor::Current => message("options-monitor-current"),
                Monitor::Primary => message("options-monitor-primary"),
                Monitor::Index(at) => Data::Text((at + 1).to_string()),
            },
            Self::Reflex => match s.reflex {
                ReflexMode::Off => Data::Label(LABEL_OFF),
                ReflexMode::On => Data::Label(LABEL_ON),
                ReflexMode::Boost => message("options-reflex-boost"),
            },
            Self::DlssModel => match look.dlss_model {
                DlssModel::Auto => Data::Label(super::options::LABEL_AUTO),
                model => Data::Text(model.to_string()),
            },
            Self::HdrBrightness => Data::Text(format!("{:.0} nits", look.display.scene_white_nits)),
            Self::Switch(switch) => switch.data(s),
            Self::AllSettings => message("options-open-f8"),
        }
    }

    /// Moves to the next (or previous) value and records the change for the config file. Whether it may is for the caller
    /// (`Setting::advance`): these settings are as stored, where the upscaler can be Auto.
    pub fn step(self, s: &mut Settings, changed: &mut Partial, forward: bool) -> bool {
        let before = *s;
        match self {
            Self::AllSettings => return false,
            Self::Switch(switch) => switch.step(s, changed, forward),
            Self::Level(group) if !s.has_levels() => {
                return Self::plain(group).is_some_and(|row| row.step(s, changed, forward));
            }
            Self::Look => {
                switch_look(s);
                *changed = s.appearance_layer().or(*changed);
            }
            Self::Level(group) => {
                let next = next_level(group, s, forward);
                s.select_level(group, next);
                *changed = s.appearance_layer().or(*changed);
                changed.smoke_quality = Some(s.smoke_quality);
            }
            Self::RayTracing => {
                let running = blackbox_render::ray_session() == RaySession::On;
                let now = s.ray_mode(running).unwrap_or(RayMode::Reflections);
                s.select_rays(pick(&RayMode::ALL, now, forward));
                changed.ray_tracing = Some(s.ray_tracing);
                changed.appearance = Some(s.appearance);
            }
            Self::MotionBlur => {
                s.set_blur_style(pick(&BlurStyle::ALL, s.blur_style(), forward));
                record_blur(s, changed);
            }
            Self::MotionBlurStrength => {
                s.set_blur_strength(nudge(s.blur_strength(), 0.1, forward, (0.1, 1.0)));
                record_blur(s, changed);
            }
            Self::NightBrightness => {
                s.set_night_brightness(nudge(s.night_brightness().unwrap_or(1.0), 0.1, forward, (0.2, 1.6)));
                changed.appearance = Some(s.appearance);
            }
            Self::Colours => {
                s.select_colour_look(pick(&Look::ALL, s.colour_look(), forward));
                changed.appearance = Some(s.appearance);
                changed.visual_treatment = Some(s.visual_treatment);
            }
            Self::ColourStrength => {
                let Some(now) = s.colour_strength() else { return false };
                s.set_colour_strength(nudge(now, 0.05, forward, (0.0, 1.0)));
                changed.appearance = Some(s.appearance);
            }
            Self::Bloom => {
                // The bloom and the glare of the sun go together; F8 has them apart.
                let next = nudge(s.appearance.optics.physical_bloom, 0.1, forward, (0.0, 1.0));
                s.appearance.optics.physical_bloom = next;
                s.appearance.optics.sun_glare = next;
                changed.appearance = Some(s.appearance);
            }
            Self::Vignette => {
                s.appearance.vignette = nudge(s.appearance.vignette, 0.05, forward, (0.0, 1.0));
                changed.appearance = Some(s.appearance);
            }
            Self::Wear => {
                let wear = &mut s.appearance.lighting.surface_wear;
                *wear = nudge(*wear, 0.25, forward, (0.0, 2.0));
                changed.appearance = Some(s.appearance);
            }
            Self::RainOnLens => {
                s.rain_droplet_scale = nudge(s.rain_droplet_scale, 0.1, forward, (0.0, 2.0));
                changed.rain_droplet_scale = Some(s.rain_droplet_scale);
            }
            Self::TailTrails => {
                s.tail_trail_style.enabled = !s.tail_trail_style.enabled;
                changed.tail_trail_style = Some(s.tail_trail_style);
            }
            Self::Resolution => {
                let mut all = vec![Resolution::Native];
                all.extend(SIZES.map(|(width, height)| Resolution::Pixels { width, height }));
                s.resolution = pick(&all, s.resolution, forward);
                changed.resolution = Some(s.resolution);
            }
            Self::Monitor => {
                let all = [Monitor::Current, Monitor::Primary, Monitor::Index(0), Monitor::Index(1), Monitor::Index(2)];
                s.monitor = pick(&all, s.monitor, forward);
                changed.monitor = Some(s.monitor);
            }
            Self::Reflex => {
                s.reflex = pick(&ReflexMode::ALL, s.reflex, forward);
                changed.reflex = Some(s.reflex);
            }
            Self::DlssModel => {
                s.appearance.dlss_model = pick(&DlssModel::ALL, s.appearance.dlss_model, forward);
                changed.appearance = Some(s.appearance);
            }
            Self::HdrBrightness => {
                let nits = &mut s.appearance.display.scene_white_nits;
                *nits = nudge(*nits, 10.0, forward, (80.0, 500.0));
                changed.appearance = Some(s.appearance);
            }
        }
        before != *s
    }
}

fn record_blur(s: &Settings, changed: &mut Partial) {
    changed.motion_blur = Some(s.motion_blur);
    changed.motion_blur_strength = Some(s.motion_blur_strength);
    changed.modern_blur = Some(s.modern_blur);
}

/// Go to the other look. The Enhanced one comes back as it was tuned.
fn switch_look(s: &mut Settings) {
    let mut tuned = TUNED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if s.appearance.style != VisualStyle::OriginalPc {
        *tuned = Some(*s);
        return s.select_visual_style(VisualStyle::OriginalPc);
    }
    match tuned.take() {
        Some(own) => {
            s.wear(&own);
            s.spark_style = own.spark_style;
            s.enhanced_exhaust = own.enhanced_exhaust;
        }
        None => s.select_visual_style(VisualStyle::Enhanced),
    }
}

fn level(group: Group, s: &Settings) -> Data {
    if !s.has_levels() {
        return PageSetting::plain(group).map_or(Data::Label(LABEL_OFF), |row| row.data(s));
    }
    match s.level(group) {
        Level::Off => Data::Label(LABEL_OFF),
        Level::At(quality) => Data::Text(quality.label()),
        Level::Changed => message("options-custom"),
    }
}

/// The next choice that changes something: two levels of a group can be the same. From values of one's own it is the one
/// that belongs to the preset.
fn next_level(group: Group, s: &Settings, forward: bool) -> Option<Quality> {
    let now = match s.level(group) {
        Level::Changed => return Some(s.appearance.quality),
        Level::Off => None,
        Level::At(quality) => Some(quality),
    };
    let off = group.has_off().then_some(None);
    let all: Vec<_> = off.into_iter().chain(Quality::ALL.map(Some)).collect();
    let changes = |quality: &Option<Quality>| {
        let mut asked = *s;
        asked.select_level(group, *quality);
        asked != *s
    };
    let after = std::iter::successors(Some(now), |now| Some(pick(&all, *now, forward))).skip(1);
    after.take(all.len()).find(changes).unwrap_or(now)
}

fn rays(s: &Settings, session: RaySession) -> Data {
    if session == RaySession::Unsupported {
        return message("options-unavailable");
    }
    let running = session == RaySession::On;
    let mode = match s.ray_mode(running) {
        Some(RayMode::Off) => return Data::Label(LABEL_OFF),
        Some(RayMode::Reflections) => message("options-rays-reflections"),
        Some(RayMode::Shadows) => message("options-rays-shadows"),
        Some(RayMode::Everything) => message("options-rays-everything"),
        Some(RayMode::Paths) => message("options-rays-paths"),
        None => message("options-custom"),
    };
    match (running, mode) {
        (false, Data::Text(mode)) => Data::Text(t!("options-after-restart", value = mode)),
        (_, mode) => mode,
    }
}

#[cfg(test)]
#[path = "graphics_page_tests.rs"]
mod tests;

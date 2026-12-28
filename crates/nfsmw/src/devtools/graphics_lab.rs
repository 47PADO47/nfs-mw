//! F8 graphics lab: canonical previews, explicit persistence and reversible comparisons.
mod bevy;
mod choices;
mod detail;
mod diagnostics;
mod display;
mod effects;
mod environment;
mod everyday;
mod lighting;
mod look;
mod materials;
mod presets;
mod profiles;
mod quality;
mod quick_weather;
mod reflections;
mod roads;
mod rule;
mod saved;
mod startup_weather;
mod video;
mod view;
#[cfg(test)]
mod workflow_tests;

use super::kit;
use crate::frontend::graphics_page::PageSetting;
use crate::frontend::graphics_switches::Switch;
use crate::frontend::options::Setting;
use crate::{
    app::{FrameSet, Host},
    input::{MouseCapture, UiFocus},
    settings::{PostAa, PostTonemap, Settings},
};
use bevy_app::{App, PreUpdate, Update};
use bevy_ecs::prelude::*;
use bevy_input::{ButtonInput, InputSystems, keyboard::KeyCode};
use blackbox_gfx::{AoQuality, ExperimentStats, LightingDebug, ReflectionQuality, RenderExperiments};
pub(super) use quick_weather::quick_weather;
use rule::rule;

#[derive(Resource)]
pub struct GraphicsLab {
    pub(super) recorder: super::trace::Recorder,
    pub open: bool,
    tail_preview: Option<crate::settings::TailPreview>,
    options: RenderExperiments,
    startup_options: Option<RenderExperiments>,
    tab: profiles::Tab,
    /// The pages with every single value are listed too.
    pub(super) developer: bool,
    save_requested: bool,
    disk: saved::Presets,
    profile_path: Option<std::path::PathBuf>,
    message: Option<String>,
    caps: Option<blackbox_gfx::Capabilities>,
    rays: blackbox_render::RaySession,
    display: blackbox_gfx::DisplayStatus,
    latency: blackbox_gfx::LatencyStatus,
    output_size: [u32; 2],
    render_size: [u32; 2],
    startup_quality: Option<quality::Quality>,
    startup_style: Option<crate::settings::VisualStyle>,
    startup_local_lights: Option<String>,
    stats: ExperimentStats,
    active: bool,
    restore_capture: bool,
    original: Option<(RenderExperiments, Settings)>,
    saved: Option<(RenderExperiments, Settings)>,
    environment: Option<crate::viewer::Environment>,
    environment_change: Option<crate::viewer::Environment>,
    /// Local lamp options as they were before the full day/night cycle switched them on, restored when it ends.
    cycle_lamp_restore: Option<environment::LampOptions>,
    /// `NFSMW_LAB_WEATHER`, applied once when the world is up.
    startup_weather: Option<String>,
}

impl Default for GraphicsLab {
    fn default() -> Self {
        let preset = std::env::var("NFSMW_GRAPHICS_LAB").unwrap_or_default();
        let mut options = preset_options(&preset);
        options.freeze_sun = std::env::var("NFSMW_LAB_FROZEN_SUN").as_deref() == Ok("1");
        options.lighting_debug = match std::env::var("NFSMW_LAB_DEBUG").as_deref() {
            Ok("sun") => LightingDebug::SunVisibility,
            Ok("ao") => LightingDebug::AmbientVisibility,
            Ok("cascades") => LightingDebug::Cascades,
            Ok("blockers") => LightingDebug::ShadowBlockers,
            Ok("penumbra") => LightingDebug::ShadowPenumbra,
            _ => LightingDebug::Off,
        };
        if std::env::var("NFSMW_LAB_WORLD_AMBIENT").as_deref() == Ok("0") {
            options.world_ambient = false;
        }
        Self {
            recorder: super::trace::Recorder::default(),
            open: std::env::var("NFSMW_LAB_OVERLAY").as_deref() == Ok("1")
                || (!preset.is_empty() && std::env::var("NFSMW_LAB_OVERLAY").as_deref() != Ok("0")),
            startup_options: (!preset.is_empty()
                || std::env::var("NFSMW_LAB_FROZEN_SUN").is_ok()
                || std::env::var("NFSMW_LAB_DEBUG").is_ok())
            .then_some(options),
            tab: std::env::var("NFSMW_LAB_TAB").ok().as_deref().and_then(profiles::Tab::parse).unwrap_or_default(),
            developer: false,
            tail_preview: None,
            save_requested: false,
            disk: Default::default(),
            profile_path: Settings::config_path(),
            message: None,
            caps: None,
            rays: blackbox_render::RaySession::Unsupported,
            display: Default::default(),
            latency: Default::default(),
            output_size: [0; 2],
            render_size: [0; 2],
            options,
            startup_local_lights: std::env::var("NFSMW_LAB_LAMPS").ok(),
            startup_style: std::env::var("NFSMW_LAB_STYLE").ok().and_then(|s| s.parse().ok()),
            startup_quality: std::env::var("NFSMW_LAB_QUALITY").ok().as_deref().and_then(quality::Quality::parse),
            stats: Default::default(),
            active: false,
            restore_capture: false,
            original: None,
            saved: None,
            environment: None,
            environment_change: None,
            cycle_lamp_restore: None,
            startup_weather: std::env::var("NFSMW_LAB_WEATHER").ok(),
        }
    }
}

fn preset_options(name: &str) -> RenderExperiments {
    RenderExperiments {
        original_world_materials: true,
        sun_shadows: matches!(name, "shadows" | "distance" | "detail" | "modern" | "max"),
        far_shadows: matches!(name, "distance" | "detail" | "modern" | "max"),
        contact_shadows: matches!(name, "detail" | "modern" | "max"),
        clearcoat: matches!(name, "modern" | "max"),
        car_skylight: matches!(name, "ambient" | "shadows" | "distance" | "detail" | "modern" | "max"),
        world_ambient: matches!(name, "ambient" | "shadows" | "distance" | "detail" | "modern" | "max"),
        original_shadows: !matches!(name, "shadows" | "distance" | "detail" | "modern" | "max"),
        shadow_resolution: match name {
            "max" => 4096,
            _ => 2048,
        },
        ..Default::default()
    }
}

pub fn build(app: &mut App) {
    app.init_resource::<GraphicsLab>()
        .add_systems(
            PreUpdate,
            (quality::startup, toggle, presets::hotkeys)
                .chain()
                .after(InputSystems)
                .before(crate::input::update_actions),
        )
        .add_systems(
            Update,
            sync.in_set(FrameSet::Prepare)
                .after(crate::app::render::create_renderer)
                .after(crate::app::render::create_bevy_renderer)
                .before(crate::app::cursor_update),
        )
        .add_systems(Update, apply.in_set(FrameSet::SceneUpdate).before(crate::app::render::update_scene));
}

pub(super) fn toggle(
    mut lab: ResMut<GraphicsLab>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut console: ResMut<super::Console>,
    mut capture: ResMut<MouseCapture>,
    mut focus: ResMut<UiFocus>,
    mut garage: ResMut<crate::garage::Overlay>,
) {
    // A normal shop owns a transaction. Only its confirm/cancel path can close it.
    if garage.menu {
        keys.reset(KeyCode::F8);
        lab.open = false;
        lab.sync_focus(&mut capture, &mut focus);
        capture.0 = false;
        focus.0 = false;
        return;
    }
    if keys.just_pressed(KeyCode::F8) {
        if console.open {
            console.set_open(false, &mut capture, &mut focus);
        }
        if garage.open {
            garage.set_open(false, &mut capture, &mut focus);
        }
        lab.open = !lab.open;
    }
    if keys.just_pressed(KeyCode::F5)
        || keys.just_pressed(KeyCode::F12)
        || keys.just_pressed(KeyCode::F6)
        || garage.start_requested
    {
        lab.open = false;
    }
    if lab.open && keys.just_pressed(KeyCode::Escape) {
        lab.open = false;
        keys.reset(KeyCode::Escape);
    }
    if console.open {
        lab.open = false;
    }
    lab.sync_focus(&mut capture, &mut focus);
}

fn sync(mut lab: ResMut<GraphicsLab>, mut capture: ResMut<MouseCapture>, mut focus: ResMut<UiFocus>) {
    lab.sync_focus(&mut capture, &mut focus);
}

impl GraphicsLab {
    /// One that keeps its settings in this file, for the tests of the other panels.
    #[cfg(test)]
    pub(super) fn saving_to(path: std::path::PathBuf) -> Self {
        Self { profile_path: Some(path), ..Default::default() }
    }

    /// One that was told the time and the weather of a world, for the same tests.
    #[cfg(test)]
    pub(super) fn seeing(environment: crate::viewer::Environment) -> Self {
        Self { environment: Some(environment), ..Default::default() }
    }

    #[cfg(test)]
    pub(super) fn now(&self) -> Option<crate::viewer::Environment> {
        self.environment
    }

    /// Show the page called `name`; `None` when there is none.
    pub(super) fn go_to(&mut self, name: &str) -> Option<()> {
        self.tab = profiles::Tab::parse(name)?;
        self.developer |= self.tab.for_developers();
        Some(())
    }

    pub(crate) fn open_from_menu(&mut self, capture: &mut MouseCapture, focus: &mut UiFocus) {
        self.open = true;
        self.sync_focus(capture, focus);
    }

    pub(crate) fn close(&mut self, capture: &mut MouseCapture, focus: &mut UiFocus) {
        self.open = false;
        self.sync_focus(capture, focus);
    }

    fn sync_focus(&mut self, capture: &mut MouseCapture, focus: &mut UiFocus) {
        if self.open {
            if !self.active || capture.0 {
                // Renderer creation or a scene change can request capture while the lab is open.
                self.restore_capture = capture.0;
            }
            self.active = true;
            capture.0 = false;
            focus.0 = true;
            return;
        }
        if !self.active {
            return;
        }
        self.active = false;
        capture.0 = self.restore_capture;
        focus.0 = false;
    }
}

fn apply(mut lab: ResMut<GraphicsLab>, settings: Res<Settings>, mut host: NonSendMut<Host>) {
    let _trace = blackbox_trace::scope("Diagnostics: apply graphics lab");
    if !lab.open || !settings.tail_trail_style.enabled || !settings.tail_trail_style.enhanced {
        lab.tail_preview = None;
    }
    host.scene.set_tail_preview(lab.tail_preview);
    let Some(renderer) = host.renderer.as_mut() else { return };
    renderer.set_render_experiments(settings.appearance.lighting);
    lab.caps = Some(*renderer.capabilities());
    lab.rays = blackbox_render::ray_session();
    lab.display = renderer.display_status();
    lab.latency = renderer.latency_status();
    lab.output_size = renderer.surface_size();
    lab.render_size = renderer.render_size();
    lab.stats = renderer.experiment_stats();
}

pub fn show_world(
    ctx: &egui::Context,
    lab: &mut GraphicsLab,
    settings: &mut Settings,
    metrics: &super::metrics::Metrics,
    scene: &mut dyn crate::viewer::Scene,
) {
    startup_weather::apply(&mut lab.startup_weather, settings, scene);
    read_environment(lab, scene);
    show(ctx, lab, settings, metrics);
    if let Some(value) = lab.environment_change.take() {
        scene.set_environment(value);
    }
}

/// The lighting options clamped into range, when `settings` holds some that are not. [`show`] puts them in range every
/// UI pass, open or not; the UI pass that is skipped does it through this.
pub(super) fn out_of_range_lighting(settings: &Settings) -> Option<RenderExperiments> {
    let clean = settings.appearance.lighting.sanitized();
    (clean != settings.appearance.lighting).then_some(clean)
}

/// The page of the time and the weather, as the World panel shows it. What it changed of the world, if anything.
pub(super) fn weather_page(
    ui: &mut egui::Ui,
    lab: &mut GraphicsLab,
    settings: &mut Settings,
) -> Option<crate::viewer::Environment> {
    lab.options = settings.appearance.lighting;
    environment::now(ui, lab, settings);
    settings.appearance.lighting = lab.options.sanitized();
    lab.environment_change.take()
}

/// Write `changes` of another panel to the settings file now. The graphics never count them as unsaved.
pub(super) fn save_elsewhere(lab: &mut GraphicsLab, changes: &crate::settings::Partial) -> anyhow::Result<()> {
    saved::saved_elsewhere(lab, changes);
    let Some(path) = lab.profile_path.as_deref() else { anyhow::bail!("there is no settings folder") };
    crate::settings::write_file(path, changes)
}

/// What the scene says of its time and weather, for the pages that show them.
pub(super) fn read_environment(lab: &mut GraphicsLab, scene: &dyn crate::viewer::Scene) {
    lab.environment = scene.environment();
}

pub fn show(ctx: &egui::Context, lab: &mut GraphicsLab, settings: &mut Settings, metrics: &super::metrics::Metrics) {
    lab.options = settings.appearance.lighting;
    let old_shadow = lab.options.sun_shadows;
    view::show(ctx, lab, settings, metrics);
    settings.appearance.lighting = lab.options.sanitized();
    if old_shadow != lab.options.sun_shadows {
        settings.shadows = match (lab.options.sun_shadows, settings.appearance.quality) {
            (false, _) => crate::settings::ShadowQuality::Off,
            (true, crate::settings::GraphicsQuality::Low) => crate::settings::ShadowQuality::Low,
            (true, crate::settings::GraphicsQuality::Balanced) => crate::settings::ShadowQuality::Medium,
            (true, crate::settings::GraphicsQuality::High | crate::settings::GraphicsQuality::VeryHigh) => {
                crate::settings::ShadowQuality::High
            }
        };
    }
    if lab.save_requested {
        lab.save_requested = false;
        saved::save_startup(lab, settings);
    }
}

#[cfg(test)]
#[path = "graphics_lab_tests.rs"]
mod tests;

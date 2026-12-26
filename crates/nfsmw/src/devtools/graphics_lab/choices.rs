//! The pages everyone sees: the choices of the game's own Video menu (`frontend/graphics_page.rs`), live and side by side.
//! While rows are picked from all pages, only what has no row on a developer page is drawn.
use super::kit::{self, Fmt};
use super::*;
use crate::settings::levels::{Group, Level, RayMode};
use crate::settings::{GraphicsQuality as Quality, VisualTreatment};

/// Below the style and the quality on the first page.
pub(super) fn simple(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings) {
    let native = super::view::blackbox(lab, settings);
    if native {
        rays(ui, lab, settings);
        night(ui, lab, settings);
    }
    if !kit::searching(ui.ctx()) {
        let d = super::profiles::defaults(settings);
        let mut blur = match settings.motion_blur {
            true => settings.motion_blur_strength,
            false => 0.0,
        };
        let help = "At high speed. 0 is off.";
        if kit::slider(ui, "Motion blur", &mut blur, 0.0..=1.0, d.motion_blur_strength, Fmt::NUMBER, help) {
            settings.motion_blur = blur > 0.0;
            if settings.motion_blur {
                settings.motion_blur_strength = blur;
            }
        }
        if native {
            colours(ui, settings, &d);
        }
    }
    let help = "Lists the pages with every single value. The search finds them either way.";
    if kit::toggle(ui, "Developer pages", &mut lab.developer, None, help) && !lab.developer {
        lab.tab = super::profiles::Tab::Overview;
    }
}

pub(super) fn advanced(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings) {
    if !super::view::blackbox(lab, settings) {
        kit::note(ui, "These choices are for the native renderer.");
        return;
    }
    kit::heading(ui, "Quality");
    settings.appearance.lighting = lab.options;
    kit::needs(ui, settings.has_levels(), "Not in the Original PC style.", |ui| {
        for (group, label, help) in LEVELS {
            level(ui, settings, group, label, help);
        }
    });
    lab.options = settings.appearance.lighting;
    super::everyday::traffic(ui, settings);
    if kit::searching(ui.ctx()) {
        return;
    }
    let d = super::profiles::defaults(settings);
    super::everyday::show(ui, lab, settings, &d);
    kit::heading(ui, "Picture");
    let look = &mut settings.appearance;
    let help = "Light scattered by a lens.";
    let glow = &mut look.optics.physical_bloom;
    kit::slider(ui, "Glow", glow, 0.0..=1.0, d.appearance.optics.physical_bloom, Fmt::NUMBER, help);
    kit::slider(ui, "Dark corners", &mut look.vignette, 0.0..=1.0, d.appearance.vignette, Fmt::NUMBER, "");
    let wear = &mut lab.options.surface_wear;
    let usual = d.appearance.lighting.surface_wear;
    kit::slider(ui, "Wear and dirt", wear, 0.0..=2.0, usual, Fmt::TIMES, "On walls and ground.");
    let drops = &mut settings.rain_droplet_scale;
    kit::slider(ui, "Rain on the lens", drops, 0.0..=2.0, d.rain_droplet_scale, Fmt::TIMES, "0 hides the drops.");
    super::look::film(ui, settings);
    kit::heading(ui, "Effects");
    kit::toggle(ui, "Tyre smoke", &mut settings.tire_smoke, d.tire_smoke, "");
    kit::toggle(ui, "Skid marks", &mut settings.skid_marks, d.skid_marks, "");
    kit::toggle(ui, "Sparks", &mut settings.collision_sparks, d.collision_sparks, "");
    kit::toggle(ui, "Exhaust flames", &mut settings.exhaust_flames, d.exhaust_flames, "");
    kit::toggle(ui, "Speed trails", &mut settings.speed_trails, d.speed_trails, "");
    let trails = &mut settings.tail_trail_style.enabled;
    kit::toggle(ui, "Nitrous light trails", trails, d.tail_trail_style.enabled, "");
}

const LEVELS: [(Group, &str, &str); 7] = [
    (
        Group::Shadows,
        "Shadow quality",
        "How sharp the sun's shadows are and how far they reach. Medium frame rate cost.",
    ),
    (
        Group::Reflections,
        "Reflection quality",
        "In paint, windows and wet roads. Medium frame rate cost, and up to 2 GB of video memory with ray tracing.",
    ),
    (
        Group::Lamps,
        "Lamp lighting",
        "How many street lamps and headlights light the world, and their shadows. Medium frame rate cost at night.",
    ),
    (Group::Surface, "Surface detail", "Depth in walls and grain in the asphalt. Hardly any frame rate cost."),
    (Group::Ambient, "Ambient shade quality", "The soft shade in corners and under cars. Low frame rate cost."),
    (Group::World, "World quality", "How far away scenery is drawn in full. Low frame rate cost."),
    (Group::Car, "Car quality", "The models of all cars."),
];

fn level(ui: &mut egui::Ui, settings: &mut Settings, group: Group, label: &str, help: &str) {
    let mut at = settings.level(group);
    let own = Level::At(settings.appearance.quality);
    let off = group.has_off().then_some(Level::Off);
    let all: Vec<Level> = off.into_iter().chain(Quality::ALL.map(Level::At)).collect();
    let name = |level: &Level| {
        match level {
            Level::Off => "Off",
            Level::At(Quality::Low) => "Low",
            Level::At(Quality::Balanced) => "Medium",
            Level::At(Quality::High) => "High",
            Level::At(Quality::VeryHigh) => "Ultra",
            Level::Changed => "Own mix",
        }
        .to_owned()
    };
    if !kit::pick_named(ui, label, &mut at, &all, own, name, help) {
        return;
    }
    match at {
        Level::Off => settings.select_level(group, None),
        Level::At(quality) => settings.select_level(group, Some(quality)),
        Level::Changed => {}
    }
}

fn rays(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings) {
    use blackbox_render::{RaySession, ray_session};
    let session = ray_session();
    settings.appearance.lighting = lab.options;
    kit::needs(ui, session != RaySession::Unsupported, "Needs a card with ray tracing, on Vulkan.", |ui| {
        let mut mode = settings.ray_mode(session == RaySession::On);
        let all = RayMode::ALL.map(Some);
        let name = |mode: &Option<RayMode>| {
            match mode {
                Some(RayMode::Off) => "Off",
                Some(RayMode::Reflections) => "Reflections",
                Some(RayMode::Shadows) => "And shadows",
                Some(RayMode::Everything) => "Everything",
                None => "Own mix",
            }
            .to_owned()
        };
        let help = match session {
            RaySession::On => "True reflections, then the sun's shadows, then light that bounces off the street.",
            _ => "Starts with the next session: save and restart.",
        };
        if kit::pick_named(ui, "Ray tracing", &mut mode, &all, None::<Option<RayMode>>, name, help)
            && let Some(mode) = mode
        {
            settings.select_rays(mode);
        }
    });
    lab.options = settings.appearance.lighting;
}

fn night(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings) {
    settings.appearance.lighting = lab.options;
    let on = settings.has_levels() && lab.options.full_day_night;
    kit::needs(ui, on, "Needs the Enhanced style with day and night.", |ui| {
        let usual = settings.night_brightness();
        let mut value = usual.unwrap_or(1.0);
        let help = "The night sky and the moonlight together. The Sky page has them apart.";
        if kit::slider(ui, "Night brightness", &mut value, 0.2..=1.6, 1.0, Fmt::TIMES, help) {
            settings.set_night_brightness(value);
        }
    });
    lab.options = settings.appearance.lighting;
}

fn colours(ui: &mut egui::Ui, settings: &mut Settings, d: &Settings) {
    let all = [VisualTreatment::Off, VisualTreatment::High, VisualTreatment::Reference];
    let name = |treatment: &VisualTreatment| {
        match treatment {
            VisualTreatment::Off => "Off",
            VisualTreatment::Low => "Subtle",
            VisualTreatment::High => "Original",
            VisualTreatment::Reference => "Mod",
        }
        .to_owned()
    };
    let help = "The colours the original gives the city by day.";
    kit::pick_named(ui, "Colour style", &mut settings.visual_treatment, &all, d.visual_treatment, name, help);
    let mut strength = settings.appearance.treatment_strength.unwrap_or_else(|| settings.visual_treatment.strength());
    let usual = d.appearance.treatment_strength.unwrap_or_else(|| d.visual_treatment.strength());
    kit::needs(ui, settings.visual_treatment != VisualTreatment::Off, "The colour style is off.", |ui| {
        if kit::slider(ui, "Colour strength", &mut strength, 0.0..=1.0, usual, Fmt::NUMBER, "") {
            settings.appearance.treatment_strength = Some(strength);
        }
    });
}

#[cfg(test)]
#[path = "choices_tests.rs"]
mod tests;

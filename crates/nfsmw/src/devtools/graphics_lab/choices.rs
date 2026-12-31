//! The pages everyone sees: the choices of the game's own Video menu (`frontend/graphics_page.rs`), live and side by side.
//! While rows are picked from all pages, only what has no row on a developer page is drawn.
use super::kit::{self, Fmt};
use super::*;
use crate::settings::GraphicsQuality as Quality;
use crate::settings::levels::{Group, Level, RayMode};

/// Below the style and the quality on the first page.
pub(super) fn simple(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings) {
    let native = super::view::blackbox(lab, settings);
    if native {
        rays(ui, lab, settings);
        night(ui, lab, settings);
    }
    if !kit::searching(ui.ctx()) {
        let d = super::profiles::defaults(settings);
        super::effects::blur_style(ui, settings, &d);
        rule(ui, lab.missing_page(settings, PageSetting::MotionBlurStrength), |ui| {
            let mut strength = settings.blur_strength();
            if kit::slider(ui, "Motion blur strength", &mut strength, 0.0..=1.0, d.blur_strength(), Fmt::NUMBER, "") {
                settings.set_blur_strength(strength);
            }
        });
        if native {
            super::look::colours(ui, lab, settings, &d);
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
    let bloom = lab.missing_page(settings, PageSetting::Bloom);
    let worn = lab.missing_page(settings, PageSetting::Wear);
    let look = &mut settings.appearance;
    rule(ui, bloom, |ui| {
        let (bloom, usual) = (&mut look.optics.physical_bloom, d.appearance.optics.physical_bloom);
        kit::slider(ui, "Bloom", bloom, 0.0..=1.0, usual, Fmt::NUMBER, "Bright lights glow softly.");
    });
    kit::slider(
        ui,
        "Vignette",
        &mut look.vignette,
        0.0..=1.0,
        d.appearance.vignette,
        Fmt::NUMBER,
        "Darkens the corners.",
    );
    let wear = &mut lab.options.surface_wear;
    let usual = d.appearance.lighting.surface_wear;
    rule(ui, worn, |ui| {
        kit::slider(ui, "Surface wear", wear, 0.0..=2.0, usual, Fmt::TIMES, "On walls and ground.");
    });
    let drops = &mut settings.rain_droplet_scale;
    kit::slider(ui, "Lens droplet size", drops, 0.0..=2.0, d.rain_droplet_scale, Fmt::TIMES, "0 hides the drops.");
    super::look::film(ui, settings);
    kit::heading(ui, "Effects");
    kit::toggle(ui, "Tire smoke", &mut settings.tire_smoke, d.tire_smoke, "");
    kit::toggle(ui, "Skid marks", &mut settings.skid_marks, d.skid_marks, "");
    kit::toggle(ui, "Collision sparks", &mut settings.collision_sparks, d.collision_sparks, "");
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
        "Local light quality",
        "How many street lamps and headlights light the world, and their shadows. Medium frame rate cost at night.",
    ),
    (Group::Surface, "Surface quality", "Depth in walls and grain in the asphalt. Hardly any frame rate cost."),
    (Group::Ambient, "Ambient occlusion", "The soft shade in corners and under cars. Low frame rate cost."),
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
            Level::Changed => "Custom",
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
    use blackbox_render::RaySession;
    let session = lab.rays;
    settings.appearance.lighting = lab.options;
    rule(ui, lab.missing_page(settings, PageSetting::RayTracing), |ui| {
        let mut mode = settings.ray_mode(session == RaySession::On);
        let all = RayMode::ALL.map(Some);
        let name = |mode: &Option<RayMode>| {
            match mode {
                Some(RayMode::Off) => "Off",
                Some(RayMode::Reflections) => "Reflections",
                Some(RayMode::Shadows) => "And shadows",
                Some(RayMode::Everything) => "Everything",
                Some(RayMode::Paths) => "Path tracing",
                None => "Custom",
            }
            .to_owned()
        };
        let help = match session {
            RaySession::On => {
                "True reflections, then the sun's shadows, then light that bounces off the street, then on from surface to surface."
            }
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
    rule(ui, lab.missing_page(settings, PageSetting::NightBrightness), |ui| {
        let usual = settings.night_brightness();
        let mut value = usual.unwrap_or(1.0);
        let help = "The night sky and the moonlight together. The Sky page has them apart.";
        if kit::slider(ui, "Night brightness", &mut value, 0.2..=1.6, 1.0, Fmt::TIMES, help) {
            settings.set_night_brightness(value);
        }
    });
    lab.options = settings.appearance.lighting;
}

#[cfg(test)]
#[path = "choices_tests.rs"]
mod tests;

//! What cars mirror: the capture of their surroundings, the traced reflections and the rear-view mirror.
use super::kit::{self, Fmt};
use super::*;
use crate::frontend::graphics_options::GraphicsSetting;
use crate::settings::{MirrorTint, ReflectionSize, reflection_res};
use blackbox_gfx::reflection::{content::ReflectionContent, distance::ReflectionDistance};

/// The names of the RT texture budgets, with the memory each takes.
const RT_TEXTURES: [&str; 4] = ["Low", "Balanced", "High", "Very high"];

pub(super) fn show(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings) {
    let all = profiles::defaults(settings);
    let d = all.appearance.lighting;
    let local = lab.caps.is_some_and(|c| c.local_reflections);
    kit::heading(ui, "Cars");
    kit::needs(ui, lab.caps.is_none_or(|c| c.local_reflections), "This renderer has none.", |ui| {
        let help = "The street around the car in its paint. Higher updates it more often.";
        kit::pick(ui, "Car reflections", &mut settings.reflections, &ReflectionQuality::ALL, all.reflections, help);
    });
    let traced = lab.missing_switch(settings, Switch::RayReflections);
    let textures = lab.missing_switch(settings, Switch::RayTextures);
    let o = &mut lab.options;
    kit::needs(ui, local, "Needs the native renderer.", |ui| {
        let help = "Mirrors what is on screen where it can.";
        kit::toggle(ui, "Screen-space reflections", &mut o.screen_reflections, d.screen_reflections, help);
        let help = "Updates 60, 20 or 10 times a second (high, medium, low) in place of every frame.";
        kit::toggle(ui, "Limit reflection update rate", &mut o.cached_reflections, d.cached_reflections, help);
    });
    rule(ui, traced, |ui| {
        rays(ui, o, &d);
        rule(ui, textures, |ui| texture_detail(ui, o, &d));
    });
    kit::heading(ui, "Cars at night");
    let help = "1 is as bright as the street it mirrors; higher looks glossier.";
    let value = &mut o.car_night_reflections;
    kit::slider(ui, "Night reflection strength", value, 0.25..=3.0, d.car_night_reflections, Fmt::TIMES, help);
    let help = "Lamps, signs and lit windows in the paint.";
    let value = &mut o.car_light_strength;
    kit::slider(ui, "Light reflections in paint", value, 0.0..=5.0, d.car_light_strength, Fmt::TIMES, help);
    let help = "How large a street lamp looks in the paint. 0 is a point.";
    kit::slider(ui, "Light source size", &mut o.car_lamp_size, 0.0..=1.0, d.car_lamp_size, Fmt::METRES, help);
    kit::needs(ui, local, "Needs the native renderer.", |ui| {
        capture(ui, lab, settings, &all);
        mirror(ui, settings, &all);
    });
}

/// The textures things have in traced reflections.
pub(super) fn texture_detail(ui: &mut egui::Ui, o: &mut RenderExperiments, d: &RenderExperiments) {
    let help = "Textures in all RT reflections: up to 2 GB of video memory, hardly any frame rate. A change can pause the game for a moment.";
    let name = |quality: &u32| RT_TEXTURES[(*quality).min(3) as usize].to_owned();
    let value = &mut o.ray_texture_quality;
    kit::pick_named(ui, "RT texture quality", value, &[0, 1, 2, 3], d.ray_texture_quality, name, help);
}

fn rays(ui: &mut egui::Ui, o: &mut RenderExperiments, d: &RenderExperiments) {
    let help = "Traced reflections in Enhanced paint, glass, rims and chrome.";
    kit::toggle(ui, "RT car reflections", &mut o.ray_car_reflections, d.ray_car_reflections, help);
    let help = "Lights what a reflection shows as the world is lit: dark at night, with pools of lamp light.";
    kit::toggle(ui, "Night lighting in RT reflections", &mut o.car_rt_lamp_lighting, d.car_rt_lamp_lighting, help);
    kit::slider(ui, "RT reflection distance", &mut o.ray_car_range, 40.0..=800.0, d.ray_car_range, Fmt::METRES, "");
    let help = "0 shows only the simpler surroundings, 1 the traced ones.";
    kit::slider(ui, "RT reflection strength", &mut o.ray_car_blend, 0.0..=1.0, d.ray_car_blend, Fmt::NUMBER, help);
}

fn capture(ui: &mut egui::Ui, lab: &GraphicsLab, settings: &mut Settings, d: &Settings) {
    kit::heading(ui, "Environment map");
    let edge = reflection_res::cube_pixels(settings, lab.output_size[1]);
    let mut size = settings.reflection_cube_size;
    let sizes = reflection_res::CUBE_SIZES.map(ReflectionSize::Fixed);
    let name = |size: &ReflectionSize| match size {
        ReflectionSize::Fixed(edge) => format!("{edge} px"),
        _ => format!("Automatic ({edge} px)"),
    };
    let help = "Pixels a side of the picture of the surroundings.";
    if kit::pick_named(ui, "Cubemap resolution", &mut size, &sizes, d.reflection_cube_size, name, help) {
        settings.reflection_cube_size = size;
    }
    let missing = lab.missing(settings, Setting::Graphics(GraphicsSetting::ReflectionContent));
    let extra = &mut settings.reflection_extra;
    let default = d.reflection_extra;
    rule(ui, missing, |ui| {
        let mut on = extra.content.includes_traffic();
        let help = "Other cars show in your paint and windows.";
        if kit::toggle(ui, "Traffic in reflections", &mut on, default.content.includes_traffic(), help) {
            extra.content = match on {
                true => ReflectionContent::Restored,
                false => ReflectionContent::Original,
            };
        }
    });
    let mut choices = ReflectionDistance::ALL.to_vec();
    if !choices.contains(&extra.distance) {
        choices.push(extra.distance);
    }
    let help = "How far the surroundings are drawn. The quality levels use 100, 200, 300 and 500 m.";
    kit::pick(ui, "Reflection distance", &mut extra.distance, &choices, default.distance, help);
    if let ReflectionDistance::Meters(ref mut metres) = extra.distance {
        kit::slider(ui, "Custom reflection distance", metres, 25..=2000, None, Fmt::METRES, "");
    }
}

fn mirror(ui: &mut egui::Ui, settings: &mut Settings, d: &Settings) {
    kit::heading(ui, "Rear-view mirror");
    let name = |size: &ReflectionSize| reflection_res::size_label(*size).to_string();
    let help = "The height of the mirror's picture. Auto takes a sixth of the screen.";
    let value = &mut settings.reflection_mirror_size;
    kit::pick_named(ui, "Mirror resolution", value, &reflection_res::MENU_SIZES, d.reflection_mirror_size, name, help);
    let name = |tint: &MirrorTint| reflection_res::tint_label(*tint).to_string();
    let all = [MirrorTint::NONE, MirrorTint::STOCK];
    kit::pick_named(ui, "Mirror tint", &mut settings.mirror_tint, &all, d.mirror_tint, name, "The original's color.");
}

//! The single values on the Advanced page that everyone looks for. Each has its row on a developer page too, under the
//! same name, so the page leaves them out while rows are searched.
use super::kit::{self, Fmt};
use super::*;
use crate::settings::{RoadReflections, TextureFiltering, TrafficPreset};

/// How far traffic goes. Its other row is in the World panel (F5), so this one is always searched.
pub(super) fn traffic(ui: &mut egui::Ui, settings: &mut Settings) {
    kit::heading(ui, "Distance");
    let mut preset = settings.traffic_preset();
    let name = |preset: &TrafficPreset| preset.label().to_owned();
    let help = "How far away traffic appears and how long it stays. Reference is the original.";
    if kit::pick_named(ui, "Traffic range", &mut preset, &TrafficPreset::ALL[..2], None, name, help) {
        settings.select_traffic_preset(preset);
    }
}

pub(super) fn show(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings, d: &Settings) {
    let help = "How far away scenery and small things are drawn in full. Low frame rate cost.";
    detail::draw_distance(ui, settings, help);
    let name = |filtering: &TextureFiltering| filtering.label().to_owned();
    let value = &mut settings.texture_filtering;
    let help = "Keeps the road sharp into the distance. Hardly any frame rate cost.";
    kit::pick_named(ui, "Texture filtering", value, &TextureFiltering::ALL, d.texture_filtering, name, help);
    let light = &d.appearance.lighting;
    kit::heading(ui, "Ray tracing");
    kit::needs(
        ui,
        lab.ray_reflections_available,
        "Turn on Ray tracing on the Overview page, save and restart.",
        |ui| {
            rays(ui, &mut lab.options, light);
        },
    );
    kit::heading(ui, "Shadows and light");
    kit::needs(ui, settings.has_levels(), "Not in the Original PC style.", |ui| {
        sun(ui, &mut lab.options, light);
    });
    kit::heading(ui, "Wet roads");
    let ready = lab.caps.is_some_and(|caps| caps.projected_reflections) && lab.options.original_world_materials;
    kit::needs(ui, ready, "Needs the native renderer and the original road materials.", |ui| {
        wet(ui, &mut lab.options, settings, d);
    });
}

fn rays(ui: &mut egui::Ui, o: &mut RenderExperiments, d: &RenderExperiments) {
    let help = "Paint, glass and rims mirror what is really around them. Low frame rate cost.";
    kit::toggle(ui, "RT car reflections", &mut o.ray_car_reflections, d.ray_car_reflections, help);
    let help = "Wet roads also mirror what is outside the picture. No frame rate cost over the normal ones.";
    kit::toggle(ui, "RT road reflections", &mut o.ray_road_reflections, d.ray_road_reflections, help);
    let help = "Shadows that are sharp where they start. Medium frame rate cost.";
    kit::toggle(ui, "RT sun shadows", &mut o.ray_sun_shadows, d.ray_sun_shadows, help);
    kit::needs(ui, o.ray_sun_shadows, "Turn on RT sun shadows.", |ui| {
        let help = "They soften far from what casts them. Medium frame rate cost.";
        kit::toggle(ui, "RT soft shadows", &mut o.ray_soft_shadows, d.ray_soft_shadows, help);
    });
    let help = "Light that bounces off streets and walls. Low frame rate cost.";
    kit::toggle(ui, "RT global illumination", &mut o.bounce_light, d.bounce_light, help);
    reflections::texture_detail(ui, o, d);
}

fn sun(ui: &mut egui::Ui, o: &mut RenderExperiments, d: &RenderExperiments) {
    let cascades = o.sun_shadows && o.shadow_projection.is_none();
    kit::needs(ui, cascades, "Turn on the shadows first.", |ui| {
        let help = "Sharp where a shadow touches, soft farther away. Low frame rate cost.";
        kit::toggle(ui, "Soft shadows", &mut o.soft_shadows, d.soft_shadows, help);
        let help = "Beams of sunlight through the air. Hardly any frame rate cost.";
        kit::toggle(ui, "Sun shafts", &mut o.sun_shafts, d.sun_shafts, help);
    });
    let help = "Fine shade where things touch the ground. Hardly any frame rate cost.";
    kit::toggle(ui, "Contact shadows", &mut o.contact_shadows, d.contact_shadows, help);
    let help = "Air lit by the lamps, more of it in mist and rain. 0 is off. Low frame rate cost.";
    kit::slider(ui, "Volumetric fog", &mut o.local_light_fog, 0.0..=4.0, d.local_light_fog, Fmt::TIMES, help);
}

fn wet(ui: &mut egui::Ui, o: &mut RenderExperiments, settings: &mut Settings, d: &Settings) {
    let help = "Damp asphalt and puddles that dry up. Medium frame rate cost while the road is wet.";
    let light = &d.appearance.lighting;
    kit::toggle(ui, "Enhanced wet roads", &mut o.enhanced_wet_surfaces, light.enhanced_wet_surfaces, help);
    let mut on = settings.road_reflections != RoadReflections::Off;
    let help = "The street mirrored in a wet road. Medium frame rate cost while the road is wet.";
    if kit::toggle(ui, "Road reflections", &mut on, d.road_reflections != RoadReflections::Off, help) {
        settings.road_reflections = RoadReflections::switched(on, o.enhanced_wet_surfaces);
    }
    let help = "Drops splash on the car and run back over it with speed.";
    kit::toggle(ui, "Rain on cars", &mut settings.enhanced_weather.car_rain, d.enhanced_weather.car_rain, help);
}

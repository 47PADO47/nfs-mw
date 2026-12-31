//! The roads: the asphalt and its wear, the paint on it (`docs/specs/road-surface-detail.md`), and what rain does to it.
use super::kit::{self, Fmt};
use super::*;
use crate::settings::{RoadReflectionResolution, RoadReflections};

pub(super) fn show(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings) {
    let d = profiles::defaults(settings);
    asphalt(ui, &mut lab.options, &d.appearance.lighting);
    wet(ui, lab, settings, &d);
}

fn asphalt(ui: &mut egui::Ui, o: &mut RenderExperiments, d: &RenderExperiments) {
    kit::heading(ui, "Asphalt");
    let help = "Fine stone and grit up close, over the original road textures.";
    kit::toggle(ui, "Asphalt detail", &mut o.road_detail, d.road_detail, help);
    if o.road_detail {
        let value = &mut o.road_detail_strength;
        kit::slider(ui, "Detail strength", value, 0.0..=3.0, d.road_detail_strength, Fmt::TIMES, "");
        let help = "The size of one repeat. Smaller is finer grit.";
        let value = &mut o.road_detail_scale;
        kit::slider(ui, "Detail tile size", value, 0.25..=4.0, d.road_detail_scale, Fmt::METRES, help);
        let value = &mut o.road_detail_distance;
        kit::slider(ui, "Detail distance", value, 5.0..=120.0, d.road_detail_distance, Fmt::METRES, "");
    }
    let help = "Tone, grime and wear differ from street to street. Road mods set how much per city (F3).";
    kit::toggle(ui, "Road variation", &mut o.road_variation, d.road_variation, help);
    if o.road_variation {
        let value = &mut o.road_variation_strength;
        kit::slider(ui, "Variation strength", value, 0.0..=2.0, d.road_variation_strength, Fmt::TIMES, "");
        let value = &mut o.road_variation_scale;
        kit::slider(
            ui,
            "Variation size",
            value,
            10.0..=120.0,
            d.road_variation_scale,
            Fmt::METRES,
            "The largest patches.",
        );
        let help = "Polished tire tracks with a darker middle.";
        kit::toggle(ui, "Wheel paths", &mut o.road_variation_wheel_paths, d.road_variation_wheel_paths, help);
        let help = "Worn, scuffed and faded lines, with dirt towards the gutter.";
        kit::toggle(ui, "Road marking wear", &mut o.road_variation_paint, d.road_variation_paint, help);
        let help = "Oil drips, tar seams, rubber at crossings and skid marks.";
        kit::toggle(ui, "Oil, tar and rubber", &mut o.road_variation_stains, d.road_variation_stains, help);
        let help = "Leaves along curbs and in quiet corners.";
        kit::toggle(ui, "Fallen leaves", &mut o.road_variation_leaves, d.road_variation_leaves, help);
    }
    let help = "Lines and crossings are smoother than the asphalt and light up in your headlights.";
    kit::toggle(ui, "Road marking material", &mut o.road_paint, d.road_paint, help);
    if o.road_paint {
        let value = &mut o.road_paint_retroreflection;
        let help = "How brightly lines return your headlights.";
        kit::slider(
            ui,
            "Road marking retroreflection",
            value,
            0.0..=3.0,
            d.road_paint_retroreflection,
            Fmt::TIMES,
            help,
        );
        let help = "Raised reflectors along the yellow center lines.";
        kit::toggle(ui, "Raised markers", &mut o.road_paint_markers, d.road_paint_markers, help);
    }
}

fn wet(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings, d: &Settings) {
    let light = &d.appearance.lighting;
    kit::heading(ui, "Rain and puddles");
    let rays = lab.missing_switch(settings, Switch::RayReflections);
    rule(ui, lab.missing_switch(settings, Switch::WetRoads), |ui| {
        let o = &mut lab.options;
        let help = "Damp asphalt, puddles that stay in place and dry up, and reflections in both. Off: the original's road mirror.";
        kit::toggle(ui, "Enhanced wet roads", &mut o.enhanced_wet_surfaces, light.enhanced_wet_surfaces, help);
        if !o.enhanced_wet_surfaces {
            return original(ui, settings, d);
        }
        let mut on = settings.road_reflections != RoadReflections::Off;
        if kit::toggle(ui, "Road reflections", &mut on, true, "The street mirrored in a wet road.") {
            settings.road_reflections = RoadReflections::switched(on, true);
        }
        rule(ui, rays, |ui| {
            let help = "Traced reflections also show what is outside the picture. Off uses what is on screen.";
            kit::toggle(ui, "RT road reflections", &mut o.ray_road_reflections, light.ray_road_reflections, help);
        });
        let help =
            "Drops splash on the car, run back over it with speed and leave it as spray. Off: beads that sit still.";
        let cars = &mut settings.enhanced_weather.car_rain;
        kit::toggle(ui, "Rain on cars", cars, d.enhanced_weather.car_rain, help);
        let help = "Pools in wheel tracks and along the curb that drain slowly after rain.";
        kit::toggle(ui, "Road drainage", &mut o.road_drainage, light.road_drainage, help);
        let help = "Uneven puddles along curbs and in wheel tracks, and darker asphalt at night. Needs Road drainage.";
        kit::toggle(ui, "Detailed wet roads", &mut o.wet_road_detail, light.wet_road_detail, help);
        let help = "Small puddles and soft lamp streaks on sidewalks in the rain. Needs Road drainage.";
        kit::toggle(ui, "Detailed wet sidewalks", &mut o.wet_sidewalk_detail, light.wet_sidewalk_detail, help);
        let help = "Gloss outside the puddles: 0 is matte, 1 is nearly standing water.";
        kit::slider(ui, "Wet sheen", &mut o.wet_sheen, 0.0..=1.0, light.wet_sheen, Fmt::NUMBER, help);
        let help = "Lamps, signs and lit windows in the wet road.";
        kit::slider(
            ui,
            "Light reflections in wet roads",
            &mut o.wet_light_strength,
            0.0..=5.0,
            light.wet_light_strength,
            Fmt::TIMES,
            help,
        );
        kit::group(ui, "Puddle and reflection details", |ui| puddles(ui, lab, light, rays.is_none()));
    });
}

fn puddles(ui: &mut egui::Ui, lab: &mut GraphicsLab, d: &RenderExperiments, rays: bool) {
    let o = &mut lab.options;
    kit::toggle(
        ui,
        "Puddle ripples",
        &mut o.puddle_ripples,
        d.puddle_ripples,
        "Rings of falling drops in the puddles.",
    );
    kit::slider(ui, "Puddle ripple strength", &mut o.water_ripples, 0.0..=2.0, d.water_ripples, Fmt::TIMES, "");
    kit::slider(ui, "Puddle coverage", &mut o.puddle_coverage, 0.0..=1.0, d.puddle_coverage, Fmt::NUMBER, "");
    kit::slider(ui, "Puddle size", &mut o.puddle_scale, 2.0..=30.0, d.puddle_scale, Fmt::METRES, "");
    let help = "How far a reflected ray goes. Farther costs more.";
    let value = &mut o.road_reflection_range;
    kit::slider(ui, "Road reflection distance", value, 80.0..=800.0, d.road_reflection_range, Fmt::METRES, help);
    let help = "The share of that distance over which reflections fade.";
    let value = &mut o.road_reflection_fade;
    kit::slider(ui, "Road reflection fade", value, 0.1..=0.9, d.road_reflection_fade, Fmt::NUMBER, help);
    kit::needs(ui, rays && o.ray_road_reflections, "For RT road reflections.", |ui| {
        let help = "0 shows only the simpler surroundings, 1 the traced ones.";
        kit::slider(
            ui,
            "RT reflection strength",
            &mut o.ray_road_blend,
            0.0..=1.0,
            d.ray_road_blend,
            Fmt::NUMBER,
            help,
        );
        let help = "Takes the color from the picture where a ray hits something on screen.";
        let value = &mut o.ray_road_screen_reuse;
        kit::slider(ui, "RT screen color reuse", value, 0.0..=1.0, d.ray_road_screen_reuse, Fmt::NUMBER, help);
    });
}

/// The original's own capture of the street, mirrored in the road.
fn original(ui: &mut egui::Ui, settings: &mut Settings, d: &Settings) {
    let name = |value: &RoadReflections| value.label().to_owned();
    let value = &mut settings.road_reflections;
    kit::pick_named(
        ui,
        "Road reflection detail",
        value,
        &RoadReflections::ALL,
        d.road_reflections,
        name,
        "What the road mirrors.",
    );
    kit::needs(ui, settings.road_reflections != RoadReflections::Off, "The road mirror is off.", |ui| {
        let name = |value: &RoadReflectionResolution| value.label().to_owned();
        let value = &mut settings.road_reflection_resolution;
        let all = &RoadReflectionResolution::ALL;
        kit::pick_named(ui, "Road reflection resolution", value, all, d.road_reflection_resolution, name, "");
    });
}

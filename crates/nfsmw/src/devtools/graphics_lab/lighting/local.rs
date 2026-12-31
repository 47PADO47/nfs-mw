//! The lamps: street and tunnel fixtures, headlights, police bars, the fog they light and the shadows they cast.
use super::*;

/// Counts the lights and shadows can be held to.
const COUNTS: [u32; 9] = [0, 2, 4, 8, 16, 24, 32, 48, 64];

pub(super) fn show(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &Settings) {
    let d = profiles::defaults(settings).appearance.lighting;
    let o = &mut lab.options;
    kit::heading(ui, "Local lights");
    kit::toggle(
        ui,
        "Street lights",
        &mut o.local_street_lights,
        d.local_street_lights,
        "They light the road at night.",
    );
    let help =
        "Warm lamps in side streets, cooler ones on main roads, a few weak or flickering. Needs Street light flares.";
    kit::toggle(ui, "Varied street lights", &mut o.local_street_variety, d.local_street_variety, help);
    let help = "Traffic lights, signs and shop windows light the street at night.";
    kit::toggle(ui, "Sign and window lights", &mut o.local_city_lights, d.local_city_lights, help);
    kit::toggle(ui, "Tunnel lights", &mut o.local_lamps, d.local_lamps, "");
    kit::toggle(
        ui,
        "Player headlights",
        &mut o.local_headlights,
        d.local_headlights,
        "Beams from your car's own lamps.",
    );
    let help = "Red light behind your car and, at night, nearby cars ahead. Brighter while braking.";
    kit::toggle(ui, "Tail lights", &mut o.local_tail_lights, d.local_tail_lights, help);
    let help = "Beams of the nearest cars.";
    kit::toggle(ui, "Traffic headlights", &mut o.local_traffic_headlights, d.local_traffic_headlights, help);
    let help = "Up to four police cars flash red and blue onto the road and the cars around them.";
    kit::toggle(ui, "Police light bars", &mut o.local_emergency_lights, d.local_emergency_lights, help);
    let help = "At night the helicopter keeps its light on you. It changes nothing about the chase.";
    kit::toggle(ui, "Helicopter searchlight", &mut o.heli_searchlight, d.heli_searchlight, help);
    kit::toggle(
        ui,
        "Street light flares",
        &mut o.street_optics,
        d.street_optics,
        "Glow in mist and rain around the lamps.",
    );
    kit::toggle(
        ui,
        "Headlight and tail light flares",
        &mut o.vehicle_glare,
        d.vehicle_glare,
        "Stars round headlights that face you, a glow round tail lights.",
    );
    kit::group(ui, "Light strength and range", |ui| {
        let times = Fmt::TIMES;
        kit::slider(
            ui,
            "Street light strength",
            &mut o.local_street_strength,
            0.0..=5.0,
            d.local_street_strength,
            times,
            "",
        );
        kit::slider(
            ui,
            "Street light range",
            &mut o.local_street_range,
            10.0..=120.0,
            d.local_street_range,
            Fmt::METRES,
            "",
        );
        let help = "The lamp heads themselves, not what they light.";
        kit::slider(ui, "Street light glow", &mut o.local_street_glow, 0.0..=2.0, d.local_street_glow, times, help);
        kit::slider(
            ui,
            "Tunnel light strength",
            &mut o.local_light_strength,
            0.0..=5.0,
            d.local_light_strength,
            times,
            "",
        );
        let value = &mut o.local_headlight_strength;
        kit::slider(ui, "Headlight strength", value, 0.0..=5.0, d.local_headlight_strength, times, "");
        let help = "Times the reach of the car's own lamps, set in the garage.";
        let value = &mut o.local_player_beam_reach;
        kit::slider(ui, "Headlight range", value, 0.75..=2.0, d.local_player_beam_reach, times, help);
        let value = &mut o.local_player_beam_lift;
        kit::slider(
            ui,
            "Headlight angle",
            value,
            -1.0..=1.5,
            d.local_player_beam_lift,
            Fmt::unit("°"),
            "Raises the beam.",
        );
        let value = &mut o.local_traffic_headlight_strength;
        kit::slider(ui, "Traffic headlight strength", value, 0.0..=5.0, d.local_traffic_headlight_strength, times, "");
        let value = &mut o.local_emergency_strength;
        kit::slider(ui, "Light bar strength", value, 0.0..=5.0, d.local_emergency_strength, times, "");
        let value = &mut o.local_city_strength;
        kit::slider(ui, "Sign and window light strength", value, 0.0..=3.0, d.local_city_strength, times, "");
        let value = &mut o.heli_searchlight_strength;
        kit::slider(ui, "Searchlight strength", value, 0.0..=3.0, d.heli_searchlight_strength, times, "");
        let help = "Shine on glossy surfaces. 0 skips it.";
        let value = &mut o.local_specular_strength;
        kit::slider(ui, "Local light specular", value, 0.0..=1.0, d.local_specular_strength, Fmt::NUMBER, help);
    });
    kit::group(ui, "Volumetric fog and sun shafts", |ui| {
        kit::toggle(
            ui,
            "Sun shafts",
            &mut o.sun_shafts,
            d.sun_shafts,
            "Beams of sunlight through the air. Needs sun shadows.",
        );
        kit::slider(
            ui,
            "Sun shaft strength",
            &mut o.sun_shaft_strength,
            0.0..=4.0,
            d.sun_shaft_strength,
            Fmt::TIMES,
            "",
        );
        let help = "Air lit by the lamps, more of it in mist and rain. 0 turns it off.";
        kit::slider(ui, "Volumetric fog", &mut o.local_light_fog, 0.0..=4.0, d.local_light_fog, Fmt::TIMES, help);
        let value = &mut o.local_light_fog_distance;
        kit::slider(ui, "Volumetric fog distance", value, 80.0..=600.0, d.local_light_fog_distance, Fmt::METRES, "");
        kit::pick(ui, "Volumetric fog lights", &mut o.local_light_fog_count, &COUNTS, d.local_light_fog_count, "");
        let name = |quality: &u32| ["Low", "Medium", "High"][(*quality as usize).clamp(1, 3) - 1].to_owned();
        let value = &mut o.local_light_fog_quality;
        kit::pick_named(ui, "Volumetric fog quality", value, &[1, 2, 3], d.local_light_fog_quality, name, "");
    });
    kit::group(ui, "Light limits and shadows", |ui| {
        let help = "Beyond this many the farthest lamps fade out.";
        let limits = [8, 16, 32, 64, 128, 192, 256];
        kit::pick(ui, "Maximum active lights", &mut o.local_light_limit, &limits, d.local_light_limit, help);
        let help = "How far lamps light the road.";
        let value = &mut o.local_light_distance;
        kit::slider(ui, "Local light distance", value, 80.0..=1000.0, d.local_light_distance, Fmt::METRES, help);
        let value = &mut o.local_traffic_limit;
        kit::pick(ui, "Traffic cars with beams", value, &[0, 2, 4, 6, 8], d.local_traffic_limit, "");
        let mib = o.local_shadow_count * o.local_shadow_resolution.pow(2) * 4 / (1024 * 1024);
        let help =
            format!("Headlights come first. Uses {mib} MiB, and up to as much again for lamps that stand still.");
        kit::pick(ui, "Shadow-casting lights", &mut o.local_shadow_count, &COUNTS, d.local_shadow_count, &help);
        let value = &mut o.local_shadow_resolution;
        kit::pick(
            ui,
            "Local shadow resolution",
            value,
            &[512, 1024, 2048],
            d.local_shadow_resolution,
            "Pixels a side of each map.",
        );
        let value = &mut o.local_shadow_filter;
        kit::slider(ui, "Local shadow softness", value, 0.0..=3.0, d.local_shadow_filter, Fmt::NUMBER, "");
        let value = &mut o.local_shadow_distance;
        kit::slider(ui, "Local shadow distance", value, 20.0..=400.0, d.local_shadow_distance, Fmt::METRES, "");
        let help = "Shadows from tail lights and light bars too.";
        kit::toggle(ui, "Vehicle light shadows", &mut o.moving_spill_shadows, d.moving_spill_shadows, help);
    });
}

//! The time of day and the weather, a page of the World panel (F5); and how the sky and the night look, a page of Graphics (F8).
use super::kit::{self, Fmt};
use super::*;
use crate::devtools::panels::{Panel, Request};
use crate::settings::{DayTime, RainStyle};
use crate::viewer::{Environment, SunMode};

/// The time and the weather of the running world: for this session only.
pub(in crate::devtools) fn now(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings) {
    kit::heading(ui, "Time");
    let Some(before) = lab.environment else {
        kit::note(ui, "Start driving to change the time and the weather.");
        return;
    };
    let mut value = before;
    time(ui, lab, &mut value);
    let help = "Holds the sun where it is. Clouds still drift.";
    kit::toggle(ui, "Freeze time", &mut lab.options.freeze_sun, false, help);
    let nights = match lab.options.full_day_night {
        true => "On",
        false => "Off",
    };
    let help = "Real nights with a moon. Set in Graphics, Sky.";
    if kit::link(ui, "Day/night cycle", nights, help) {
        kit::request(ui.ctx(), Request::Page { panel: Panel::GraphicsLab, page: "sky" });
    }
    weather(ui, &mut value, settings);
    if value != before {
        lab.environment = Some(value);
        lab.environment_change = Some(value);
    }
}

/// The hour of the day: the usual ones, and any other.
pub(super) fn hour(ui: &mut egui::Ui, value: &mut Environment) {
    let names = DayTime::ALL.map(DayTime::label);
    let help = "Without the day/night cycle, hours after dusk keep the light of dusk: the original has no night.";
    if let Some(at) = kit::buttons(ui, "Time of day", &names, help) {
        value.hour = DayTime::ALL[at].hour();
        value.sun_mode = SunMode::CustomClock;
    }
    let clock = Fmt::shown(|hour| clock_text(hour as f32));
    let own = value.sun_mode == SunMode::CustomClock;
    kit::needs(ui, own, "Set Sun cycle to Clock.", |ui| {
        kit::slider(ui, "Clock hour", &mut value.hour, 0.0..=23.99, None, clock, "Clouds move along with it.");
    });
}

fn time(ui: &mut egui::Ui, lab: &mut GraphicsLab, value: &mut Environment) {
    hour(ui, value);
    kit::group(ui, "Time of day details", |ui| {
        let modes = [SunMode::CustomClock, SunMode::OriginalCycle, SunMode::FixedPhase];
        let name = |mode: &SunMode| match mode {
            SunMode::CustomClock => "Clock".to_owned(),
            SunMode::OriginalCycle => "Original".to_owned(),
            SunMode::FixedPhase => "Fixed".to_owned(),
        };
        let help =
            "Original moves the sun to and fro in 18 minutes and never sets. Fixed holds it at one point of that path.";
        if kit::pick_named(ui, "Sun cycle", &mut value.sun_mode, &modes, SunMode::CustomClock, name, help)
            && value.sun_mode != SunMode::CustomClock
        {
            set_full_cycle(lab, false);
        }
        kit::needs(ui, value.sun_mode == SunMode::FixedPhase, "Set Sun to Fixed.", |ui| {
            kit::slider(ui, "Sun position", &mut value.sun_phase, 0.05..=0.95, 0.5, Fmt::NUMBER, "");
        });
        let fmt = Fmt::SECONDS.log();
        let value = &mut value.seconds_per_hour;
        kit::slider(ui, "Game hour length", value, 10.0..=3600.0, 150.0, fmt, "How fast the clock runs.");
    });
}

/// `hour` as a clock shows it.
pub(in crate::devtools) fn clock_text(hour: f32) -> String {
    let minutes = (hour * 60.0).round() as u32 % 1440;
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// The weather of the whole city. A choice takes back what the rows below held.
pub(super) fn mode(ui: &mut egui::Ui, value: &mut Environment, settings: &mut Settings) {
    use crate::settings::WeatherMode;
    let help = "Original changes from place to place. Continuous is one weather everywhere that slowly goes over into the \
                next. Or keep one kind. Races and story scenes with weather of their own keep it.";
    let name = |mode: &WeatherMode| mode.label().to_owned();
    let mode = &mut settings.enhanced_weather.mode;
    if !kit::pick_named(ui, "Weather", mode, &WeatherMode::ALL, WeatherMode::Original, name, help) {
        return;
    }
    settings.always_rain = false;
    settings.rain_amount.0 = 100;
    value.cloud_override = None;
    value.road_wetness_override = None;
}

pub(super) fn clouds(ui: &mut egui::Ui, value: &mut Environment) {
    let covers = [None, Some(0.0), Some(0.5), Some(1.0)];
    let name = |cover: &Option<f32>| match cover {
        None => "By weather".to_owned(),
        Some(cover) if *cover <= 0.0 => "Clear".to_owned(),
        Some(cover) if *cover >= 1.0 => "Overcast".to_owned(),
        Some(cover) if *cover == 0.5 => "Cloudy".to_owned(),
        Some(cover) => format!("{:.0}%", cover * 100.0),
    };
    let help = "By weather follows the choice above; Original has a map of the city for it.";
    if kit::pick_named(ui, "Clouds", &mut value.cloud_override, &covers, Some(None), name, help) {
        value.settle_clouds = true;
    }
}

fn weather(ui: &mut egui::Ui, value: &mut Environment, settings: &mut Settings) {
    kit::heading(ui, "Weather");
    mode(ui, value, settings);
    clouds(ui, value);
    if let Some(cover) = value.cloud_override.as_mut() {
        kit::slider(ui, "Cloud cover", cover, 0.0..=1.0, None, Fmt::NUMBER, "");
    }
    rain(ui, settings);
    let wets = [None, Some(0.0), Some(0.5), Some(1.0)];
    let name = |wet: &Option<f32>| match wet {
        None => "By rain".to_owned(),
        Some(wet) if *wet <= 0.0 => "Dry".to_owned(),
        Some(wet) if *wet >= 1.0 => "Wet".to_owned(),
        Some(wet) if *wet == 0.5 => "Damp".to_owned(),
        Some(wet) => format!("{:.0}%", wet * 100.0),
    };
    let help = "By rain gets wet in the rain and dries after it.";
    kit::pick_named(ui, "Road wetness", &mut value.road_wetness_override, &wets, Some(None), name, help);
    if let Some(wet) = value.road_wetness_override.as_mut() {
        kit::slider(ui, "Wetness amount", wet, 0.0..=1.0, None, Fmt::NUMBER, "");
    }
    let [clouds, target, rain] = [value.cloud_intensity, value.cloud_target, value.rain_intensity];
    let wet = value.road_wetness;
    kit::note(ui, &format!("Now: clouds {clouds:.2} (going to {target:.2}), rain {rain:.2}, wet {wet:.2}"));
    if !value.authored_clouds {
        kit::warn(ui, "The city's weather map is not loaded: Original stays clear.");
    }
}

pub(super) fn rain(ui: &mut egui::Ui, settings: &mut Settings) {
    let mut rain = settings.always_rain.then_some(settings.rain_amount.0);
    let amounts = [None, Some(0), Some(50), Some(100)];
    let name = |rain: &Option<u8>| match rain {
        None => "By weather".to_owned(),
        Some(0) => "Dry".to_owned(),
        Some(50) => "Light".to_owned(),
        Some(100) => "Heavy".to_owned(),
        Some(amount) => format!("{amount}%"),
    };
    if kit::pick_named(
        ui,
        "Rain",
        &mut rain,
        &amounts,
        Some(None),
        name,
        "By weather follows the choice above; Original rains where and when the game did.",
    ) {
        settings.always_rain = rain.is_some();
        settings.rain_amount.0 = rain.unwrap_or(100);
    }
    kit::needs(ui, settings.always_rain, "Choose Light or Heavy first.", |ui| {
        let mut amount = f32::from(settings.rain_amount.0) / 100.0;
        let help = "How hard it rains.";
        if kit::slider(ui, "Rain amount", &mut amount, 0.0..=1.0, 1.0, Fmt::NUMBER, help) {
            settings.rain_amount.0 = (amount * 100.0).round() as u8;
        }
    });
    let styles = RainStyle::ALL.map(|(style, _)| style);
    let name = |style: &RainStyle| match style {
        RainStyle::Original => "Original".to_owned(),
        RainStyle::Enhanced => "Enhanced".to_owned(),
    };
    let help = "The falling rain. Original: the 2005 game's. Enhanced: every drop at its own place in the world, slanted by \
                the wind.";
    let style = &mut settings.enhanced_weather.rain_style;
    kit::pick_named(ui, "Rain style", style, &styles, RainStyle::Enhanced, name, help);
    let help = "Water drops on the camera. Off by default.";
    kit::toggle(ui, "Lens droplets", &mut settings.enhanced_weather.lens_drops, false, help);
}

/// How the sky and the night look.
pub(super) fn sky(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings) {
    let d = profiles::defaults(settings).appearance.lighting;
    kit::heading(ui, "Sky");
    let help = "The hour, the clouds and the rain are in World, Weather.";
    if kit::link(ui, "Time and weather", "World", help) {
        kit::request(ui.ctx(), Request::Page { panel: Panel::ExtraOptions, page: "weather" });
    }
    let o = &mut lab.options;
    let help = "Sky colors by the sun, a sun disk and clouds that move with the wind. Off: the original's painted sky.";
    kit::toggle(ui, "Enhanced sky", &mut o.enhanced_sky, d.enhanced_sky, help);
    kit::needs(ui, o.enhanced_sky, "Turn on Enhanced sky.", |ui| {
        let help = "Clouds dim the sunlight as they pass.";
        kit::toggle(ui, "Cloud shadows", &mut o.cloud_shadows, d.cloud_shadows, help);
        kit::group(ui, "Sky details", |ui| {
            let times = Fmt::TIMES;
            let help = "0 holds the clouds still.";
            kit::slider(ui, "Cloud speed", &mut o.sky_wind_speed, 0.0..=12.0, d.sky_wind_speed, times, help);
            kit::slider(ui, "Sky brightness", &mut o.sky_brightness, 0.25..=2.0, d.sky_brightness, times, "");
            let help = "Only how it looks: shadows and light stay the same.";
            kit::slider(ui, "Sun disk size", &mut o.sky_sun_size, 0.5..=3.0, d.sky_sun_size, times, help);
            let value = &mut o.sky_sun_brightness;
            kit::slider(ui, "Sun disk brightness", value, 0.0..=3.0, d.sky_sun_brightness, times, help);
            let help = "Extra orange in the sky and clouds near a low sun.";
            let value = &mut o.sky_sunset_warmth;
            kit::slider(ui, "Sunset warmth", value, 0.0..=2.0, d.sky_sunset_warmth, times, help);
        });
    });
    storms(ui, settings);
    kit::heading(ui, "Night");
    let mut cycle = lab.options.full_day_night;
    let help = "Real nights with a moon, and lamps that come on by themselves. Without it, dusk is as dark as it gets.";
    if kit::toggle(ui, "Day/night cycle", &mut cycle, d.full_day_night, help) {
        set_full_cycle(lab, cycle);
    }
    let o = &lab.options;
    let mut night = o.experimental_night;
    let help = "Night at any hour, to look at. The day/night cycle replaces it.";
    let changed = kit::toggle(ui, "Always night", &mut night, d.experimental_night, help);
    if changed {
        always_night(lab, night);
    }
    let o = &mut lab.options;
    let dark = o.experimental_night || o.full_day_night;
    kit::needs(ui, dark, "Turn on Day/night cycle, or Always night.", |ui| {
        let value = &mut o.night_sky_brightness;
        kit::slider(ui, "Night sky brightness", value, 0.05..=0.4, d.night_sky_brightness, Fmt::NUMBER, "");
        let help = "The light of the city on the clouds. It is weaker out of town. Needs the enhanced sky.";
        kit::slider(ui, "City sky glow", &mut o.city_sky_glow, 0.0..=2.0, d.city_sky_glow, Fmt::NUMBER, help);
        let help = "The share of night light that comes from the moon and casts shadows. The rest is soft.";
        kit::slider(ui, "Moonlight", &mut o.moonlight, 0.0..=1.0, d.moonlight, Fmt::NUMBER, help);
        let help = "How much of it a full overcast takes away.";
        let value = &mut o.moon_cloud_block;
        kit::slider(ui, "Cloud cover over the moon", value, 0.0..=1.0, d.moon_cloud_block, Fmt::NUMBER, help);
    });
    kit::needs(ui, o.full_day_night, "Turn on Day/night cycle.", |ui| {
        let help = "Headlights come on at dusk, in tunnels and in heavy rain. The lights key still works.";
        kit::toggle(ui, "Automatic headlights", &mut o.auto_player_lights, d.auto_player_lights, help);
    });
    kit::heading(ui, "Lens droplets");
    let value = &mut settings.rain_droplet_scale;
    kit::slider(ui, "Lens droplet size", value, 0.0..=2.0, 0.5, Fmt::TIMES, "0 hides them, 1 is the original's size.");
}

fn storms(ui: &mut egui::Ui, settings: &mut Settings) {
    let d = profiles::defaults(settings).enhanced_weather;
    let weather = &mut settings.enhanced_weather;
    kit::heading(ui, "Lightning");
    let help = "Heavy rain brings lightning, and thunder follows by distance. Works with every weather mode except \
                Original, which keeps the original's thunder alone.";
    kit::toggle(ui, "Lightning", &mut weather.lightning, d.lightning, help);
    kit::needs(ui, weather.lightning, "Turn on Lightning.", |ui| {
        let help = "One soft swell of light per strike, without flicker.";
        kit::toggle(ui, "Reduced flashes", &mut weather.reduced_flashes, d.reduced_flashes, help);
    });
}

/// The night that ignores the clock, with the lamps that light it.
fn always_night(lab: &mut GraphicsLab, on: bool) {
    lab.options.experimental_night = on;
    if !on {
        return;
    }
    set_full_cycle(lab, false);
    let o = &mut lab.options;
    o.experimental_night = true;
    for lamp in
        [&mut o.local_lamps, &mut o.local_street_lights, &mut o.local_headlights, &mut o.local_traffic_headlights]
    {
        *lamp = true;
    }
}

/// The local lamp options the full day/night cycle switches on, as they were before.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LampOptions([bool; 6]);

fn lamps(o: &mut RenderExperiments) -> [&mut bool; 6] {
    [
        &mut o.local_lamps,
        &mut o.local_street_lights,
        &mut o.local_headlights,
        &mut o.local_traffic_headlights,
        &mut o.local_tail_lights,
        &mut o.local_emergency_lights,
    ]
}

/// Turn the full day/night cycle on or off from the lab. On: the manual night ends, the lamps light (their previous
/// values kept) and the sun moves to the custom clock, sent to the world at once. Off: each lamp the cycle switched on
/// returns to its previous value; one switched off meanwhile stays off.
pub(super) fn set_full_cycle(lab: &mut GraphicsLab, on: bool) {
    lab.options.full_day_night = on;
    if !on {
        let Some(previous) = lab.cycle_lamp_restore.take() else { return };
        for (option, was) in lamps(&mut lab.options).into_iter().zip(previous.0) {
            *option &= was;
        }
        return;
    }
    lab.cycle_lamp_restore = Some(LampOptions(lamps(&mut lab.options).map(|option| *option)));
    lab.options = lab.options.with_nights();
    let Some(value) = &mut lab.environment else { return };
    value.sun_mode = SunMode::CustomClock;
    lab.environment_change = Some(*value);
}

#[cfg(test)]
mod cycle_tests {
    use super::*;

    #[test]
    fn the_cycle_takes_the_custom_clock_and_restores_the_lamps_it_lit() {
        let mut lab = GraphicsLab {
            environment: Some(crate::viewer::Environment { sun_mode: SunMode::FixedPhase, ..Default::default() }),
            ..Default::default()
        };
        lab.options.local_lamps = true;
        lab.options.local_street_lights = false;
        lab.options.local_tail_lights = false;
        lab.options.experimental_night = true;
        set_full_cycle(&mut lab, true);
        assert!(lab.options.full_day_night && !lab.options.experimental_night);
        assert!(lamps(&mut lab.options).iter().all(|option| **option));
        assert_eq!(lab.environment_change.map(|value| value.sun_mode), Some(SunMode::CustomClock));
        lab.options.local_lamps = false;
        set_full_cycle(&mut lab, false);
        assert!(!lab.options.full_day_night);
        assert!(!lab.options.local_lamps, "a lamp switched off during the cycle stays off");
        assert!(!lab.options.local_street_lights && !lab.options.local_tail_lights, "lamps the cycle lit go back off");
        assert!(lab.cycle_lamp_restore.is_none());
        let before = lab.options;
        set_full_cycle(&mut lab, false);
        assert_eq!(lab.options, before, "turning an inactive cycle off changes nothing");
    }
}

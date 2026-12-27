//! The time and the weather on the home page: a whole look in one press, and the rows that are changed most often.
use super::kit;
use super::*;
use crate::viewer::{Environment, SunMode};

/// An hour with its weather.
struct Look {
    name: &'static str,
    hour: f32,
    /// One of the choices of the row of clouds, so that it says which.
    clouds: f32,
    /// Percent.
    rain: u8,
}

const DAYS: [Look; 4] = [
    Look { name: "Sunny", hour: 13.0, clouds: 0.0, rain: 0 },
    Look { name: "Sunset", hour: 18.0, clouds: 0.0, rain: 0 },
    Look { name: "Overcast", hour: 12.0, clouds: 1.0, rain: 0 },
    Look { name: "Storm", hour: 15.0, clouds: 1.0, rain: 100 },
];
const NIGHTS: [Look; 3] = [
    Look { name: "Clear", hour: 22.0, clouds: 0.0, rain: 0 },
    Look { name: "Cloudy", hour: 22.0, clouds: 0.5, rain: 0 },
    Look { name: "Storm", hour: 22.0, clouds: 1.0, rain: 100 },
];

/// The rows. What they changed of the world, if anything.
pub(in crate::devtools) fn quick_weather(
    ui: &mut egui::Ui,
    lab: &mut GraphicsLab,
    settings: &mut Settings,
) -> Option<Environment> {
    lab.options = settings.appearance.lighting;
    let before = lab.environment.unwrap_or_default();
    let mut value = before;
    let help = "The hour, the clouds and the rain in one press.";
    if let Some(at) = kit::buttons(ui, "By day", &DAYS.map(|look| look.name), help) {
        wear(&DAYS[at], &mut value, settings);
    }
    let help = "The same at night. Turns on the day/night cycle if it is off: see Graphics, Sky.";
    if let Some(at) = kit::buttons(ui, "By night", &NIGHTS.map(|look| look.name), help) {
        if !lab.options.full_day_night {
            environment::set_full_cycle(lab, true);
        }
        wear(&NIGHTS[at], &mut value, settings);
    }
    environment::hour(ui, &mut value);
    environment::mode(ui, &mut value, settings);
    environment::clouds(ui, &mut value);
    environment::rain(ui, settings);
    let help = "Holds the sun where it is. Clouds still drift.";
    kit::toggle(ui, "Freeze time", &mut lab.options.freeze_sun, false, help);
    settings.appearance.lighting = lab.options.sanitized();
    lab.environment_change = None;
    (value != before).then(|| {
        lab.environment = Some(value);
        value
    })
}

/// The roads get wet and dry by the rain, whatever they were held at.
fn wear(look: &Look, value: &mut Environment, settings: &mut Settings) {
    value.sun_mode = SunMode::CustomClock;
    value.hour = look.hour;
    value.cloud_override = Some(look.clouds);
    value.settle_clouds = true;
    value.road_wetness_override = None;
    settings.always_rain = true;
    settings.rain_amount.0 = look.rain;
}

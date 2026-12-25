//! One weather for the whole city, over the original's weather by place (`docs/weather-modes.md`).
use blackbox_gfx::Scattering;

use super::WorldScene;
use crate::settings::WeatherMode;
use crate::weather::front::{Air, Front};

/// How far one sees in full fog, metres.
const SIGHT: f32 = 240.0;
/// Seconds in which fog makes room for a race or a scene with weather of its own.
const ASIDE: f32 = 4.0;

/// The fog's own colour: a light grey by day, dimmer and warmer with the sun at the horizon. The renderer darkens it at
/// night, as it does all air.
fn grey(sun_height: f32) -> [f32; 3] {
    const DAY: [f32; 3] = [0.70, 0.72, 0.74];
    const LOW: [f32; 3] = [0.45, 0.42, 0.42];
    let day = (sun_height / 0.35).clamp(0.0, 1.0);
    std::array::from_fn(|i| LOW[i] + (DAY[i] - LOW[i]) * day)
}

pub(super) struct CityWeather {
    front: Front,
    /// `None` until the scene has run: a mode from the settings file is there from the start, a later choice comes in.
    mode: Option<WeatherMode>,
    fog: f32,
}

impl Default for CityWeather {
    fn default() -> Self {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        Self { front: Front::new(now.map_or(1, |now| now.subsec_nanos())), mode: None, fog: 0.0 }
    }
}

impl CityWeather {
    /// From 0 to 1.
    pub fn fog(&self) -> f32 {
        self.fog
    }

    /// `clear`, the original's air, with grey fog in it: as bright from every side, and sight ends where it says.
    pub fn scattering(&self, clear: Scattering, sun_height: f32) -> Scattering {
        let fog = self.fog;
        if fog <= 0.0 {
            return clear;
        }
        // A twentieth of the light is left at the end of sight.
        let drops = 3.0 * fog * fog / (SIGHT * clear.distance_scale.max(1e-3));
        let [red, green, blue] = grey(sun_height);
        // The renderer spreads the light over the sphere.
        let full = (red + green + blue) / 3.0 * 4.0 * std::f32::consts::PI;
        Scattering {
            rayleigh: clear.rayleigh.map(|channel| channel * (1.0 - fog)),
            mie: clear.mie.map(|channel| channel * (1.0 - fog) + drops),
            g: clear.g * (1.0 - fog),
            in_scatter_scale: clear.in_scatter_scale + (full - clear.in_scatter_scale) * fog,
            fog,
            ..clear
        }
    }

    /// The colour of the horizon: `clear`, or the fog in front of it.
    pub fn colour(&self, clear: [f32; 3], sun_height: f32) -> [f32; 3] {
        let grey = grey(sun_height);
        std::array::from_fn(|i| clear[i] + (grey[i] - clear[i]) * self.fog)
    }
}

impl WorldScene {
    pub(super) fn step_city_weather(&mut self, dt: f32) {
        let mode = self.tuning.weather.mode;
        let scripted = self.rain.scripted() || self.day.has_story_overcast();
        if self.city_weather.mode != Some(mode) {
            let first = self.city_weather.mode.replace(mode).is_none();
            let now = Air { clouds: self.visible_overcast(), rain: self.rain.intensity(), fog: self.city_weather.fog };
            self.city_weather.front.choose(mode, now);
            if first {
                self.start_city_weather(mode);
            }
            if !first {
                // A new choice takes over from whatever the panels held.
                self.wet_road.override_amount = None;
                self.atmosphere.configure(None, false, self.focus(), self.rain.target());
                self.settle_weather();
            }
        }
        self.city_weather.front.step(dt);
        self.share_city_weather(scripted, dt);
    }

    fn start_city_weather(&mut self, mode: WeatherMode) {
        if mode == WeatherMode::Original {
            return;
        }
        self.settle_city_weather();
        self.rain.settle();
        self.wet_road.settle(self.rain.intensity());
        let clouds = self.atmosphere.override_amount();
        self.atmosphere.configure(clouds, true, self.focus(), self.rain.target());
    }

    /// The chosen weather at once, for a panel that holds the world still.
    pub(super) fn settle_city_weather(&mut self) {
        self.city_weather.front.settle();
        self.share_city_weather(self.rain.scripted() || self.day.has_story_overcast(), ASIDE);
    }

    fn share_city_weather(&mut self, scripted: bool, dt: f32) {
        let air = self.city_weather.front.air();
        self.wet_road.gradual = air.is_some();
        self.rain.set_city(air.map(|air| air.rain));
        self.atmosphere.set_city(air.filter(|_| !scripted).map(|air| air.clouds));
        let fog = air.filter(|_| !scripted).map_or(0.0, |air| air.fog);
        let step = (dt / ASIDE).max(0.0);
        self.city_weather.fog += (fog - self.city_weather.fog).clamp(-step, step);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fog_ends_sight_where_it_says_and_clear_air_stays_the_originals() {
        let clear = Scattering {
            rayleigh: [1e-5, 2e-5, 4e-5],
            mie: [3e-5; 3],
            g: 0.8,
            to_sun: glam::Vec3::Z,
            distance_scale: 1.5,
            in_scatter_scale: 2.0,
            fog: 0.0,
        };
        let mut weather = CityWeather::default();
        assert_eq!(weather.scattering(clear, 0.5), clear);
        assert_eq!(weather.colour([0.1, 0.2, 0.3], 0.5), [0.1, 0.2, 0.3]);
        weather.fog = 1.0;
        let foggy = weather.scattering(clear, 0.5);
        let left = (-(foggy.rayleigh[0] + foggy.mie[0]) * 1.5 * SIGHT).exp();
        assert!((0.03..0.06).contains(&left), "{left}");
        // What the surfaces fade to is the colour the sky has there.
        let faded = foggy.in_scatter_scale / (4.0 * std::f32::consts::PI);
        assert!((faded - weather.colour([0.0; 3], 0.5)[1]).abs() < 0.01, "{faded}");
        assert!(weather.colour([0.0; 3], 0.0)[1] < 0.5, "dimmer at sunset");
        let still = weather.scattering(Scattering { distance_scale: 0.0, ..clear }, 0.5);
        assert!(still.mie[0].is_finite());
    }
}

//! One weather for the whole city, over the original's weather by place (`docs/weather-modes.md`).
use blackbox_gfx::{Fog, FogBank, Scattering};
use blackbox_scenery::layout::MOST_WANTED;
use blackbox_scenery::sway::SwayFrame;

use super::WorldScene;
use crate::settings::WeatherMode;
use crate::weather::front::{Air, Front};
use crate::weather::windblown::Windblown;

/// How far one sees in full fog down by the water, metres. It is half as far again on the hills.
const SIGHT: f32 = 220.0;
/// The height up to which fog is thickest, and the height above that in which it thins to a third, metres. The coast
/// roads are at 30 m, the hills at 250.
const FOG_BASE: f32 = 30.0;
const FOG_DEPTH: f32 = 150.0;
/// How many times further one sees in a tunnel, where fog hardly gets in, and the seconds it takes to clear. More would
/// clear the open air beyond its mouth too.
const TUNNEL_SIGHT: f32 = 2.5;
const TUNNEL: f32 = 1.5;
/// How much darker fog is overhead at night than at the horizon, where the city lights it.
const NIGHT_OVERHEAD: f32 = 0.62;
/// Seconds in which fog makes room for a race or a scene with weather of its own.
const ASIDE: f32 = 4.0;
/// The share of the extra light in leaves that a full overcast takes away, so that trees dim along with the ground. All
/// of it would leave crowns without shape.
const LEAF_SHADE: f32 = 0.75;
/// How much wider and faster trees sway in the strongest wind than without it, on top of the original's own.
const SWAY_WIDER: f32 = 1.2;
const SWAY_FASTER: f32 = 1.3;

/// The fog's own colour: a light grey by day, dimmer and warmer with the sun at the horizon, and at night the glow of the
/// city, which the renderer darkens as it does all air.
fn grey(sun_height: f32, night: f32) -> [f32; 3] {
    const DAY: [f32; 3] = [0.70, 0.72, 0.74];
    const LOW: [f32; 3] = [0.45, 0.42, 0.42];
    const NIGHT: [f32; 3] = [0.43, 0.44, 0.49];
    let day = (sun_height / 0.35).clamp(0.0, 1.0);
    let night = night.clamp(0.0, 1.0);
    std::array::from_fn(|i| {
        let lit = LOW[i] + (DAY[i] - LOW[i]) * day;
        lit + (NIGHT[i] - lit) * night
    })
}

pub(super) struct CityWeather {
    front: Front,
    /// `None` until the scene has run: a mode from the settings file is there from the start, a later choice comes in.
    mode: Option<WeatherMode>,
    fog: f32,
    /// How much this weather, not the original's by place, decides: 0 to 1.
    share: f32,
    /// How far the camera is into a tunnel, 0 to 1.
    tunnel: f32,
    wind: f32,
    /// Where its gusts are, from -1 to 1.
    gust: f32,
    /// Where it goes, and how far it has come, metres.
    heading: glam::Vec2,
    blown: glam::Vec2,
    /// How far the wind has put the sway of the trees ahead of the original's clock, degrees.
    sway_ahead: f32,
    /// A scene took the weather over or gave it back: the picture cuts there, so the weather does too.
    pub(super) scene_cut: bool,
    pub windblown: Windblown,
}

impl Default for CityWeather {
    fn default() -> Self {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        Self {
            front: Front::new(now.map_or(1, |now| now.subsec_nanos())),
            mode: None,
            fog: 0.0,
            share: 0.0,
            tunnel: 0.0,
            wind: 0.0,
            gust: 0.0,
            heading: glam::Vec2::X,
            blown: glam::Vec2::ZERO,
            sway_ahead: 0.0,
            scene_cut: false,
            windblown: Windblown::default(),
        }
    }
}

impl CityWeather {
    /// From 0 to 1.
    pub fn fog(&self) -> f32 {
        self.fog
    }

    /// How windy it is, from 0 to 1.
    pub fn wind(&self) -> f32 {
        self.wind
    }

    /// How flagged scenery sways: `axis` is the original's, whose clock is at `seconds`. Wind makes it faster and wider.
    pub fn sway(&self, seconds: f32, axis: glam::Vec3) -> SwayFrame {
        let phase = (MOST_WANTED.sway.phase(seconds) + self.sway_ahead) % 360.0;
        SwayFrame {
            phase,
            axis: axis.to_array(),
            strength: 1.0 + SWAY_WIDER * self.wind * (1.0 + 0.4 * self.gust),
            wind: (self.heading * self.wind).to_array(),
            blown: self.blown.to_array(),
        }
    }

    pub(super) fn tunnel_blend(&self) -> f32 {
        self.tunnel
    }

    /// Fog stays out of tunnels.
    pub fn step_tunnel(&mut self, inside: bool, dt: f32) {
        let step = (dt / TUNNEL).max(0.0);
        self.tunnel += (f32::from(u8::from(inside)) - self.tunnel).clamp(-step, step);
    }

    /// How far one sees in the fog from the camera.
    fn sight(&self) -> f32 {
        SIGHT * (1.0 + (TUNNEL_SIGHT - 1.0) * self.tunnel)
    }

    /// Where lights, smoke and the like go out of sight: with the scenery, or sooner in the fog.
    pub fn distance_fog(&self, end: f32) -> Fog {
        let share = ((self.fog - 0.2) / 0.4).clamp(0.0, 1.0);
        let near = |clear: f32, fog: f32| clear + (fog.min(clear) - clear) * share;
        Fog { start: near(end * 0.5, self.sight() * 0.25), end: near(end, self.sight() * 1.25) }
    }

    /// How much of the extra light in leaves an overcast takes away. The original's weather keeps all of it.
    pub fn leaf_shade(&self, overcast: f32) -> f32 {
        LEAF_SHADE * self.share * overcast.clamp(0.0, 1.0)
    }

    /// `clear`, the original's air, with grey fog in it: as bright from every side, and sight ends where it says.
    pub fn scattering(&self, clear: Scattering, sun_height: f32, night: f32) -> Scattering {
        let fog = self.fog;
        if fog <= 0.0 {
            return clear;
        }
        // A twentieth of the light is left at the end of sight.
        let drops = 3.0 * fog * fog / (self.sight() * clear.distance_scale.max(1e-3));
        let night = night.clamp(0.0, 1.0);
        let low_sun = 0.55 * (sun_height / 0.06).clamp(0.0, 1.0) * (1.0 - 0.5 * (sun_height / 0.6).clamp(0.0, 1.0));
        let [red, green, blue] = grey(sun_height, night);
        // The renderer spreads the light over the sphere.
        let full = (red + green + blue) / 3.0 * 4.0 * std::f32::consts::PI;
        Scattering {
            rayleigh: clear.rayleigh.map(|channel| channel * (1.0 - fog)),
            mie: clear.mie.map(|channel| channel * (1.0 - fog) + drops),
            g: clear.g * (1.0 - fog),
            in_scatter_scale: clear.in_scatter_scale + (full - clear.in_scatter_scale) * fog,
            fog,
            bank: FogBank {
                base: FOG_BASE,
                thinning: 1.0 / FOG_DEPTH,
                sight: self.sight(),
                // The low sun shines furthest into it.
                glow: low_sun * (1.0 - night) - NIGHT_OVERHEAD * night,
            },
            ..clear
        }
    }

    /// The colour of the horizon: `clear`, or the fog in front of it.
    pub fn colour(&self, clear: [f32; 3], sun_height: f32, night: f32) -> [f32; 3] {
        let grey = grey(sun_height, night);
        std::array::from_fn(|i| clear[i] + (grey[i] - clear[i]) * self.fog)
    }
}

impl WorldScene {
    pub(super) fn step_city_weather(&mut self, dt: f32) {
        let mode = self.weather().mode;
        let scripted = self.rain.scripted() || self.day.has_story_overcast();
        if self.city_weather.mode != Some(mode) {
            let first = self.choose_city_weather(mode);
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
        self.city_weather.front.step(dt, self.day.hour());
        if std::mem::take(&mut self.city_weather.scene_cut) && mode != WeatherMode::Original {
            self.share_city_weather(scripted, ASIDE);
            return self.settle_air();
        }
        self.share_city_weather(scripted, dt);
    }

    /// Goes over to `mode` from the weather there is. Whether there was none yet.
    fn choose_city_weather(&mut self, mode: WeatherMode) -> bool {
        let first = self.city_weather.mode.replace(mode).is_none();
        let now = Air {
            clouds: self.visible_overcast(),
            rain: self.rain.intensity(),
            fog: self.city_weather.fog,
            ..Air::default()
        };
        self.city_weather.front.choose(mode, now);
        first
    }

    /// The weather of a race is there from its start.
    pub(super) fn start_race_weather(&mut self, mode: WeatherMode) {
        self.choose_city_weather(mode);
        self.start_city_weather(mode);
    }

    /// The player's own weather comes back gradually.
    pub(super) fn leave_race_weather(&mut self) {
        self.choose_city_weather(self.weather().mode);
    }

    fn start_city_weather(&mut self, mode: WeatherMode) {
        if mode == WeatherMode::Original {
            return;
        }
        self.settle_city_weather();
        self.settle_air();
    }

    /// The rain, the wet of the road and the clouds as the weather makes them in the end.
    fn settle_air(&mut self) {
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
        self.wet_road.fresh = air.filter(|_| !scripted).map_or(0.0, |air| air.fresh);
        self.rain.set_city(air.map(|air| air.rain));
        self.atmosphere.set_city(air.filter(|_| !scripted).map(|air| air.clouds));
        let fog = air.filter(|_| !scripted).map_or(0.0, |air| air.fog);
        let step = (dt / ASIDE).max(0.0);
        self.city_weather.fog += (fog - self.city_weather.fog).clamp(-step, step);
        let wind = air.filter(|_| !scripted).map_or(0.0, |air| air.wind);
        self.city_weather.wind += (wind - self.city_weather.wind).clamp(-step, step);
        self.rain.breeze().set_windy(self.city_weather.wind);
        self.city_weather.gust = self.rain.breeze().gust();
        let velocity = self.rain.wind().truncate();
        self.city_weather.heading = velocity.normalize_or(glam::Vec2::X);
        self.city_weather.blown += velocity * dt;
        let faster = MOST_WANTED.sway.rate * SWAY_FASTER * self.city_weather.wind;
        self.city_weather.sway_ahead = (self.city_weather.sway_ahead + faster * dt) % 360.0;
        let share = if air.is_some() && !scripted { 1.0 } else { 0.0 };
        self.city_weather.share += (share - self.city_weather.share).clamp(-step, step);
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
            bank: FogBank::default(),
        };
        let mut weather = CityWeather::default();
        assert_eq!(weather.scattering(clear, 0.5, 0.0), clear);
        assert_eq!(weather.colour([0.1, 0.2, 0.3], 0.5, 0.0), [0.1, 0.2, 0.3]);
        weather.fog = 1.0;
        let foggy = weather.scattering(clear, 0.5, 0.0);
        let left = (-(foggy.rayleigh[0] + foggy.mie[0]) * 1.5 * SIGHT).exp();
        assert!((0.03..0.06).contains(&left), "{left}");
        // What the surfaces fade to is the colour the sky has there.
        let faded = foggy.in_scatter_scale / (4.0 * std::f32::consts::PI);
        assert!((faded - weather.colour([0.0; 3], 0.5, 0.0)[1]).abs() < 0.01, "{faded}");
        assert!(weather.colour([0.0; 3], 0.0, 0.0)[1] < 0.5, "dimmer at sunset");
        let still = weather.scattering(Scattering { distance_scale: 0.0, ..clear }, 0.5, 0.0);
        assert!(still.mie[0].is_finite());
        // A tunnel keeps it out.
        weather.step_tunnel(true, TUNNEL);
        assert!(weather.scattering(clear, 0.5, 0.0).mie[0] < foggy.mie[0] * 0.5);
    }

    #[test]
    fn trees_keep_the_originals_sway_until_a_wind_comes() {
        let mut weather = CityWeather::default();
        let calm = weather.sway(3.0, glam::Vec3::X);
        assert_eq!((calm.phase, calm.strength, calm.wind), (MOST_WANTED.sway.phase(3.0), 1.0, [0.0; 2]));
        weather.wind = 1.0;
        let windy = weather.sway(3.0, glam::Vec3::X);
        assert!(windy.strength > 1.5 && windy.wind != [0.0; 2], "{windy:?}");
    }

    #[test]
    fn lights_go_out_of_sight_with_the_fog() {
        let mut weather = CityWeather::default();
        assert_eq!(weather.distance_fog(1000.0), Fog { start: 500.0, end: 1000.0 });
        weather.fog = 1.0;
        let fog = weather.distance_fog(1000.0);
        assert!(fog.start < SIGHT * 0.5 && (SIGHT..SIGHT * 1.5).contains(&fog.end), "{fog:?}");
        assert!(weather.distance_fog(100.0).end <= 100.0);
    }

    #[test]
    fn leaves_lose_their_extra_light_under_a_chosen_overcast_but_not_in_the_originals_weather() {
        let mut weather = CityWeather::default();
        assert_eq!(weather.leaf_shade(1.0), 0.0, "the original's own overcast");
        weather.share = 1.0;
        assert_eq!(weather.leaf_shade(0.0), 0.0, "clear");
        assert!(weather.leaf_shade(1.0) > weather.leaf_shade(0.5) && weather.leaf_shade(0.5) > 0.0);
    }
}

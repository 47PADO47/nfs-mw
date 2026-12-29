//! The time of day and the weather the player chose for one race (`docs/specs/custom-race.md` section 4), over the world's
//! own until the race ends. The player's settings are not touched. **[ours]**

use blackbox_gfx::{RenderBackend, RenderExperiments};

use crate::scenes::world::{DayClock, WorldScene};
use crate::settings::{DayTime, EnhancedWeather, WeatherMode};

/// Rain as the weather has it, not held by hand.
const FREE_RAIN: (bool, f32) = (false, 1.0);

#[derive(Default)]
pub(in crate::scenes::world) struct RaceSky {
    time: Option<Time>,
    weather: Option<Weather>,
}

struct Time {
    chosen: DayTime,
    before: DayClock,
    had_cycle: bool,
}

impl Time {
    fn restore(self, sun: &mut super::super::sun::Sun) -> DayClock {
        // A temporary night must release its cycle before update_day chooses the sun mode.
        sun.set_cycle(self.had_cycle.then(|| self.before.hour()));
        self.before
    }
}

/// Only the fixed sunny Time Trial uses scattered clouds. The player's
/// Clear choice in ordinary races retains the normal clear sky.
fn trial_clouds(trial: bool, mode: WeatherMode) -> Option<f32> {
    (trial && mode == WeatherMode::Clear).then_some(0.15)
}

struct Weather {
    chosen: WeatherMode,
    held_clouds: Option<f32>,
    /// What the panels held by hand: the clouds, the wet of the road and the rain.
    clouds: Option<f32>,
    wet: Option<f32>,
    rain: (bool, f32),
}

impl RaceSky {
    /// `options` for this race: a night needs the cycle that has one, and its lamps.
    fn options(&self, options: RenderExperiments) -> RenderExperiments {
        match self.time.as_ref().is_some_and(|time| time.chosen == DayTime::Night) && !options.full_day_night {
            true => options.with_nights(),
            false => options,
        }
    }
}

impl WorldScene {
    /// The options the world is lit with.
    pub(in crate::scenes::world) fn lighting_options(&self, renderer: &dyn RenderBackend) -> RenderExperiments {
        self.race_sky.options(renderer.render_experiments())
    }

    /// The player's weather, or the one of the race.
    pub(in crate::scenes::world) fn weather(&self) -> EnhancedWeather {
        let player = self.tuning.weather;
        EnhancedWeather { mode: self.race_sky.weather.as_ref().map_or(player.mode, |race| race.chosen), ..player }
    }

    /// Starts a race under what was chosen for it. The clock runs on from its time; the weather stays.
    pub(super) fn wear_race_sky(&mut self, time: Option<DayTime>, weather: Option<WeatherMode>, trial: bool) {
        if let Some(chosen) = time {
            let had_cycle = self.sun.cycle().is_some();
            self.race_sky.time = Some(Time { chosen, before: self.day.clone(), had_cycle });
            self.day.start_at(chosen.hour());
            self.update_day(0.0, true);
        }
        if let Some(chosen) = weather {
            let held_clouds = trial_clouds(trial, chosen);
            self.race_sky.weather = Some(Weather {
                chosen,
                held_clouds,
                clouds: self.atmosphere.override_amount(),
                wet: self.wet_road.override_amount.take(),
                rain: self.rain.setting(),
            });
            self.rain.configure(FREE_RAIN.0, FREE_RAIN.1);
            self.hold_clouds(held_clouds);
            self.start_race_weather(chosen);
        }
        self.reflection_last = None;
    }

    /// Gives the world its own time and weather back. What the player set by hand during the race stays.
    pub(super) fn shed_race_sky(&mut self) {
        let RaceSky { time, weather } = std::mem::take(&mut self.race_sky);
        if let Some(time) = time {
            self.day = time.restore(&mut self.sun);
            self.update_day(0.0, true);
            self.reflection_last = None;
        }
        let Some(before) = weather else { return };
        self.leave_race_weather();
        if self.rain.setting() == FREE_RAIN {
            self.rain.configure(before.rain.0, before.rain.1);
        }
        if self.atmosphere.override_amount() == before.held_clouds {
            self.hold_clouds(before.clouds);
        }
        self.wet_road.override_amount = self.wet_road.override_amount.or(before.wet);
        self.reflection_last = None;
    }

    fn hold_clouds(&mut self, amount: Option<f32>) {
        self.atmosphere.configure(amount, false, self.focus(), self.rain.target());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_clear_time_trial_holds_scattered_clouds() {
        assert_eq!(trial_clouds(true, WeatherMode::Clear), Some(0.15));
        assert_eq!(trial_clouds(false, WeatherMode::Clear), None);
        assert_eq!(trial_clouds(true, WeatherMode::LightRain), None);
        assert_eq!(trial_clouds(false, WeatherMode::Cloudy), None);
    }

    #[test]
    fn a_temporary_night_releases_the_cycle_before_the_fixed_sun_returns() {
        use crate::viewer::{Environment, SunMode};
        let mut before = DayClock::new(Default::default());
        before.configure(Environment { sun_mode: SunMode::FixedPhase, sun_phase: 0.25, ..Default::default() });
        let mut sun = crate::scenes::world::sun::Sun::new();
        sun.set_cycle(Some(22.0));
        let time = Time { chosen: DayTime::Night, before, had_cycle: false };
        let restored = time.restore(&mut sun).environment();
        assert!(sun.cycle().is_none());
        assert_eq!((restored.sun_mode, restored.sun_phase), (SunMode::FixedPhase, 0.25));
    }

    #[test]
    fn only_a_chosen_night_brings_the_cycle_and_its_lamps() {
        let sky = |chosen| RaceSky {
            time: Some(Time { chosen, before: DayClock::new(Default::default()), had_cycle: false }),
            weather: None,
        };
        let plain = RenderExperiments { full_day_night: false, local_street_lights: false, ..Default::default() };
        let night = sky(DayTime::Night).options(plain);
        assert!(night.full_day_night && night.local_street_lights && night.local_headlights);
        assert_eq!(sky(DayTime::Sunset).options(plain), plain);
        assert_eq!(RaceSky::default().options(plain), plain);
        let own = RenderExperiments { full_day_night: true, ..plain };
        assert_eq!(sky(DayTime::Night).options(own), own, "a player's own nights keep their lamps");
    }
}

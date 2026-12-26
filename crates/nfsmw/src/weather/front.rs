//! Weather that holds for the whole city: one kind of the player's choice, or one that goes over into the next
//! (`docs/weather-modes.md`). An addition; the original only has weather by place.
use crate::settings::WeatherMode;

/// Seconds for a full change of each part, with the slow changes of [`WeatherMode::Changing`] taking longer.
const CLOUDS: f32 = 35.0;
const RAIN: f32 = 30.0;
const FOG: f32 = 45.0;
const WIND: f32 = 20.0;
/// The rain is over for longer than it takes the sun to come through: the last puddles dry.
const FRESH: [f32; 2] = [15.0, 90.0];
const CHANGING: f32 = 2.0;

/// What the air holds, each from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Air {
    pub clouds: f32,
    pub rain: f32,
    pub fog: f32,
    /// How much of the last rain is still about once it has stopped: puddles, drops and haze.
    pub fresh: f32,
    /// Wind, apart from the breeze that is always there.
    pub wind: f32,
}

fn air_of(mode: WeatherMode) -> Air {
    let fresh = f32::from(u8::from(mode == WeatherMode::AfterRain));
    let [clouds, rain, fog, wind] = match mode {
        WeatherMode::Clear => [0.0; 4],
        WeatherMode::Original | WeatherMode::Changing | WeatherMode::Cloudy => [0.5, 0.0, 0.0, 0.0],
        WeatherMode::Overcast => [1.0, 0.0, 0.0, 0.0],
        WeatherMode::LightRain => [1.0, 0.3, 0.0, 0.0],
        WeatherMode::HeavyRain => [1.0, 0.7, 0.12, 0.35],
        WeatherMode::Storm => [1.0, 1.0, 0.18, 0.7],
        WeatherMode::Fog => [0.8, 0.0, 1.0, 0.0],
        WeatherMode::AfterRain => [0.35, 0.0, 0.06, 0.0],
        WeatherMode::Windy => [0.4, 0.0, 0.0, 1.0],
    };
    Air { clouds, rain, fog, fresh, wind }
}

/// What may follow, with its chance. Weather builds up and clears away; it does not jump from sunshine to a storm.
fn next(kind: WeatherMode) -> &'static [(WeatherMode, f32)] {
    use WeatherMode::*;
    match kind {
        Clear => &[(Cloudy, 1.0)],
        Overcast => &[(LightRain, 0.45), (Cloudy, 0.30), (Fog, 0.15), (Windy, 0.10)],
        LightRain => &[(HeavyRain, 0.35), (AfterRain, 0.40), (Overcast, 0.25)],
        HeavyRain => &[(Storm, 0.45), (LightRain, 0.55)],
        Storm => &[(HeavyRain, 0.5), (LightRain, 0.5)],
        Fog => &[(Cloudy, 0.6), (Overcast, 0.4)],
        AfterRain => &[(Clear, 0.6), (Cloudy, 0.4)],
        Windy => &[(Cloudy, 0.5), (Overcast, 0.3), (LightRain, 0.2)],
        Original | Changing | Cloudy => {
            &[(Clear, 0.36), (Overcast, 0.34), (LightRain, 0.10), (Fog, 0.08), (Windy, 0.12)]
        }
    }
}

/// How likely fog is at an hour, against its chance over the day: it comes with the morning.
fn fog_season(hour: f32) -> f32 {
    let morning = ((hour - 3.5) / 1.5).min((9.5 - hour) / 1.5).clamp(0.0, 1.0);
    0.15 + 2.85 * morning
}

/// The weather over the city while the player's mode is not the original's.
#[derive(Clone, Debug)]
pub struct Front {
    mode: WeatherMode,
    /// The kind it is, or is going to.
    kind: WeatherMode,
    air: Air,
    wait: f32,
    random: u32,
}

impl Front {
    /// `seed` makes sessions differ.
    pub fn new(seed: u32) -> Self {
        let mut front = Self {
            mode: WeatherMode::Original,
            kind: WeatherMode::Cloudy,
            air: Air::default(),
            wait: 0.0,
            random: seed | 1,
        };
        for _ in 0..4 {
            front.random();
        }
        front
    }

    /// What the air holds now, or `None` with the original's weather.
    pub fn air(&self) -> Option<Air> {
        (self.mode != WeatherMode::Original).then_some(self.air)
    }

    /// Takes the player's choice. `now` is the weather there is, from which a change starts.
    pub fn choose(&mut self, mode: WeatherMode, now: Air) {
        if mode == self.mode {
            return;
        }
        if self.mode == WeatherMode::Original {
            self.air = now;
        }
        self.mode = mode;
        match mode {
            WeatherMode::Original => {}
            // Whatever it is now stays a while before it changes.
            WeatherMode::Changing => {
                self.kind = nearest(self.air);
                self.wait = self.stay();
            }
            _ => self.kind = mode,
        }
    }

    /// The kind there is, at once.
    pub fn settle(&mut self) {
        self.air = air_of(self.kind);
    }

    /// `hour` of the day, 0 to 24.
    pub fn step(&mut self, dt: f32, hour: f32) {
        if self.mode == WeatherMode::Original || !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let changing = self.mode == WeatherMode::Changing;
        if changing {
            self.wait -= dt;
            if self.wait <= 0.0 {
                self.kind = self.follow(hour);
                self.wait = self.stay();
            }
        }
        let slow = if changing { CHANGING } else { 1.0 };
        let to = air_of(self.kind);
        let step = |now: f32, to: f32, time: f32| now + (to - now).clamp(-dt / (time * slow), dt / (time * slow));
        // Rain needs its clouds: they come before it and leave after it.
        let covered = self.air.clouds > to.rain.max(0.6) * 0.8;
        let rain = if covered { to.rain } else { to.rain.min(self.air.rain) };
        let clouds = if self.air.rain > 0.05 { to.clouds.max(self.air.clouds.min(0.95)) } else { to.clouds };
        self.air = Air {
            clouds: step(self.air.clouds, clouds, CLOUDS),
            rain: step(self.air.rain, rain, RAIN),
            fog: step(self.air.fog, to.fog, FOG),
            wind: step(self.air.wind, to.wind, WIND),
            // It cannot be over before it is.
            fresh: match self.air.rain > 0.05 {
                true => self.air.fresh,
                false => step(self.air.fresh, to.fresh, FRESH[usize::from(to.fresh < self.air.fresh)]),
            },
        };
    }

    /// Between three and eight minutes.
    fn stay(&mut self) -> f32 {
        180.0 + 300.0 * self.random()
    }

    fn follow(&mut self, hour: f32) -> WeatherMode {
        let ways = next(self.kind);
        let weight = |(kind, chance): &(WeatherMode, f32)| match kind {
            WeatherMode::Fog => chance * fog_season(hour),
            _ => *chance,
        };
        let mut left = self.random() * ways.iter().map(weight).sum::<f32>();
        for way in ways {
            let (kind, _) = way;
            left -= weight(way);
            if left <= 0.0 {
                return *kind;
            }
        }
        ways[0].0
    }

    fn random(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// The kind the air is most like.
fn nearest(air: Air) -> WeatherMode {
    let far = |mode: WeatherMode| {
        let to = air_of(mode);
        (to.clouds - air.clouds).abs() + 2.0 * (to.rain - air.rain).abs() + (to.fog - air.fog).abs()
            // These come only from a choice or from what was before.
            + (to.fresh - air.fresh).abs() + (to.wind - air.wind).abs()
    };
    let kinds = WeatherMode::ALL.into_iter().filter(|mode| mode.fixed());
    kinds.min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or(WeatherMode::Cloudy)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(front: &mut Front, seconds: f32, mut each: impl FnMut(Air)) {
        for _ in 0..(seconds * 10.0) as usize {
            front.step(0.1, 12.0);
            each(front.air().unwrap());
        }
    }

    #[test]
    fn the_original_has_no_front() {
        let mut front = Front::new(7);
        front.step(10.0, 12.0);
        assert_eq!(front.air(), None);
    }

    #[test]
    fn each_kind_is_reached_without_a_jump_and_clouds_come_before_rain() {
        for mode in WeatherMode::ALL.into_iter().filter(|mode| mode.fixed()) {
            let mut front = Front::new(7);
            front.choose(mode, Air::default());
            let mut last = Air::default();
            run(&mut front, 120.0, |air| {
                assert!((air.fresh - last.fresh).abs() < 0.01, "{mode:?}");
                for (a, b) in
                    [(air.clouds, last.clouds), (air.rain, last.rain), (air.fog, last.fog), (air.wind, last.wind)]
                {
                    assert!((a - b).abs() < 0.0051, "{mode:?}");
                }
                assert!(air.rain == 0.0 || air.clouds > 0.45, "{mode:?} {air:?}");
                last = air;
            });
            assert_eq!(last, air_of(mode));
        }
    }

    #[test]
    fn the_sky_clears_after_the_rain_has_gone() {
        let mut front = Front::new(7);
        front.choose(WeatherMode::Storm, Air::default());
        front.settle();
        front.choose(WeatherMode::Clear, Air::default());
        run(&mut front, 90.0, |air| assert!(air.rain < 0.06 || air.clouds > 0.8, "{air:?}"));
        assert_eq!(front.air(), Some(Air::default()));
    }

    #[test]
    fn changing_weather_visits_every_kind_and_starts_from_what_there_is() {
        let mut front = Front::new(7);
        front.choose(WeatherMode::Changing, Air { clouds: 1.0, rain: 1.0, ..Air::default() });
        assert_eq!(front.kind, WeatherMode::Storm);
        let mut seen = Vec::new();
        for i in 0..360_000 {
            // Five days, as fog is for the mornings.
            front.step(0.5, i as f32 / 3000.0 % 24.0);
            if !seen.contains(&front.kind) {
                seen.push(front.kind);
            }
        }
        assert_eq!(seen.len(), 9, "{seen:?}");
    }

    #[test]
    fn the_sun_comes_through_after_the_rain_and_the_last_of_it_dries_up() {
        let mut front = Front::new(7);
        front.choose(WeatherMode::Storm, Air::default());
        front.settle();
        front.choose(WeatherMode::AfterRain, Air::default());
        run(&mut front, 120.0, |air| assert!(air.fresh == 0.0 || air.rain <= 0.05, "{air:?}"));
        assert_eq!(front.air(), Some(air_of(WeatherMode::AfterRain)));
        front.choose(WeatherMode::Clear, Air::default());
        run(&mut front, 45.0, |_| {});
        assert!((0.4..0.6).contains(&front.air().unwrap().fresh), "it dries slowly");
        run(&mut front, 60.0, |_| {});
        assert_eq!(front.air(), Some(Air::default()));
        for kind in WeatherMode::ALL.into_iter().filter(|kind| *kind != WeatherMode::LightRain) {
            assert!(next(kind).iter().all(|(to, _)| *to != WeatherMode::AfterRain), "{kind:?} is not rain that ends");
        }
    }

    #[test]
    fn fog_is_for_the_early_morning() {
        let mut foggy = |hour: f32| {
            let mut front = Front::new(7);
            front.kind = WeatherMode::Cloudy;
            (0..4000).filter(|_| front.follow(hour) == WeatherMode::Fog).count()
        };
        let [morning, noon, night] = [6.5, 13.0, 23.0].map(&mut foggy);
        assert!(morning > 600 && noon < 100 && noon > 0 && night < 100, "{morning} {noon} {night}");
    }

    #[test]
    fn chances_add_up() {
        for kind in WeatherMode::ALL {
            assert!((next(kind).iter().map(|(_, chance)| chance).sum::<f32>() - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn half_clear_air_is_neither_after_the_rain_nor_windy_by_itself() {
        let air = Air { clouds: 0.36, ..Air::default() };
        assert_eq!(nearest(air), WeatherMode::Cloudy);
        assert_eq!(nearest(air_of(WeatherMode::Windy)), WeatherMode::Windy);
    }
}

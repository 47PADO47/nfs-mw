//! Player headlamp settings. Traffic always starts from its model's factory profile.
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Daytime {
    Separate,
    Dimmed,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct Optics {
    pub daytime: Daytime,
    #[serde(default)]
    pub projector: Option<bool>,
    /// Artist's warm-to-cool white mix.
    pub white: f32,
    pub brightness: f32,
    /// Outer horizontal half-angle in degrees.
    pub spread: f32,
    pub reach: f32,
}

impl Optics {
    pub const HALOGEN: Self = Self {
        projector: Some(false),
        daytime: Daytime::Dimmed,
        white: 0.12,
        brightness: 0.90,
        spread: 48.0,
        reach: 44.0,
    };
    pub const PROJECTOR: Self = Self {
        projector: Some(true),
        daytime: Daytime::Separate,
        white: 0.88,
        brightness: 1.04,
        spread: 51.0,
        reach: 55.0,
    };
    pub const CLASSIC: Self = Self {
        projector: Some(false),
        daytime: Daytime::Off,
        white: 0.18,
        brightness: 0.86,
        spread: 44.0,
        reach: 41.0,
    };

    pub fn factory(car: &str) -> Self {
        if ["TRAFTAXI", "TAXI"].iter().any(|id| car.eq_ignore_ascii_case(id)) {
            return Self::HALOGEN;
        }
        if car.eq_ignore_ascii_case("CAMARO") {
            return Self::CLASSIC;
        }
        if ["911TURBO", "911GT2", "CARRERAGT", "997S"].iter().any(|id| car.eq_ignore_ascii_case(id)) {
            return Self::PROJECTOR;
        }
        Self::default()
    }

    pub fn tint(self) -> [f32; 3] {
        let t = self.white;
        [1.0 - 0.09 * t, 0.83 + 0.15 * t, 0.64 + 0.36 * t]
    }

    fn valid(self) -> bool {
        (0.0..=1.0).contains(&self.white)
            && (0.5..=1.5).contains(&self.brightness)
            && (32.0..=62.0).contains(&self.spread)
            && (28.0..=75.0).contains(&self.reach)
    }
}

impl Default for Optics {
    fn default() -> Self {
        Self {
            projector: Some(false),
            daytime: Daytime::Dimmed,
            white: 0.50,
            brightness: 1.0,
            spread: 48.0,
            reach: 48.0,
        }
    }
}

#[derive(Default, Clone, Debug)]
pub(crate) struct Overrides {
    path: Option<PathBuf>,
    cars: BTreeMap<String, Optics>,
}

impl Overrides {
    pub fn load(config: Option<&Path>) -> Self {
        let path = config.map(|p| p.with_file_name("vehicle-lighting.toml"));
        let cars = path
            .as_deref()
            .and_then(|p| match Self::read(p) {
                Ok(cars) => Some(cars),
                Err(error) => {
                    log::warn!("Reading vehicle lighting: {error}");
                    None
                }
            })
            .unwrap_or_default();
        Self { path, cars }
    }

    fn read(path: &Path) -> anyhow::Result<BTreeMap<String, Optics>> {
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(toml::from_str(&text)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn custom(&self, car: &str) -> Option<Optics> {
        self.cars
            .get(car)
            .or_else(|| self.cars.iter().find(|(k, _)| k.eq_ignore_ascii_case(car)).map(|(_, v)| v))
            .copied()
            .filter(|v| v.valid())
            .map(|mut p| {
                if p.projector.is_none() {
                    p.projector = Optics::factory(car).projector;
                }
                p
            })
    }

    pub fn resolve(&self, car: &str) -> Optics {
        self.custom(car).unwrap_or_else(|| Optics::factory(car))
    }

    pub fn save(&mut self, car: &str, value: Option<Optics>) -> anyhow::Result<()> {
        anyhow::ensure!(!car.is_empty() && value.is_none_or(Optics::valid), "Invalid lamp settings");
        let path = self.path.as_deref().ok_or_else(|| anyhow::anyhow!("No active player profile"))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let lock =
            std::fs::File::options().create(true).truncate(false).write(true).open(path.with_extension("lock"))?;
        lock.lock()?;
        let mut cars = Self::read(path)?;
        cars.remove(&car.to_ascii_uppercase());
        if let Some(value) = value {
            cars.insert(car.to_ascii_uppercase(), value);
        }
        save_store::replace_file(path, toml::to_string(&cars)?.as_bytes())?;
        self.cars = cars;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn player_overrides_survive_reload_and_reset_independently_of_traffic() {
        let config = std::env::temp_dir().join(format!("road-lamp-test-{}", std::process::id())).join("config.toml");
        let load = || Overrides::load(Some(&config));
        let mut store = load();
        store.save("911turbo", Some(Optics::CLASSIC)).unwrap();
        store.save("TRAFTAXI", Some(Optics::PROJECTOR)).unwrap();
        assert_eq!(load().resolve("911TURBO"), Optics::CLASSIC);
        assert_eq!(Optics::factory("traftaxi"), Optics::HALOGEN);
        store.save("911turbo", None).unwrap();
        assert_eq!(load().resolve("911turbo"), Optics::PROJECTOR);
        assert_eq!(load().resolve("traftaxi"), Optics::PROJECTOR);
        assert_eq!(load().resolve("addon"), Optics::default());
        std::fs::remove_file(config.with_file_name("vehicle-lighting.toml")).unwrap();
        std::fs::remove_file(config.with_file_name("vehicle-lighting.lock")).unwrap();
        std::fs::remove_dir(config.parent().unwrap()).unwrap();
    }
}

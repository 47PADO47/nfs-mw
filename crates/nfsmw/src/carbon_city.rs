//! Whether NFS: Carbon's city joins Rockport, and where the player's Carbon install is: the `[carbon]` table of the config
//! file (`docs/specs/carbon-world.md`). It is read when a world loads.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result};
use nfsmw_data::world::carbon::{RoadPicture, open_install};
use serde::{Deserialize, Serialize};

const TABLE: &str = "carbon";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CarbonCity {
    /// The next world that loads has the city in it.
    pub enabled: bool,
    /// The folder Carbon is installed in.
    pub folder: String,
}

impl CarbonCity {
    /// The player's choice; off when there is none or it cannot be read.
    pub fn load() -> Self {
        crate::settings::Settings::config_path().map(|path| Self::read(&path)).unwrap_or_default()
    }

    fn read(path: &Path) -> Self {
        let read = || -> Result<Self> {
            let table = table(path)?;
            Ok(table.get(TABLE).cloned().map(toml::Value::try_into).transpose()?.unwrap_or_default())
        };
        read().unwrap_or_else(|e| {
            log::warn!("Carbon's city stays off: {e:#}");
            Self::default()
        })
    }

    pub fn save(&self) -> Result<()> {
        self.write(&crate::settings::Settings::config_path().context("no per-user config folder")?)
    }

    fn write(&self, path: &Path) -> Result<()> {
        let mut table = table(path)?;
        table.insert(TABLE.to_owned(), toml::Value::try_from(self)?);
        std::fs::create_dir_all(path.parent().context("no config folder")?)?;
        save_store::replace_file(path, toml::to_string(&table)?.as_bytes())
            .context("saving the choice of Carbon's city")
    }

    /// The install to join, when the city is on.
    pub fn install(&self) -> Option<PathBuf> {
        let folder = self.folder.trim().trim_matches('"');
        (self.enabled && !folder.is_empty()).then(|| PathBuf::from(folder))
    }
}

/// The city as a part of the game a mod can need: `[requires] features = ["palmont"]` (`docs/specs/mod-requirements.md`).
pub fn feature() -> blackbox_modding::host::FeatureOffer {
    let on = std::env::var_os("NFSC_GAME_DIR").is_some() || CarbonCity::load().install().is_some();
    blackbox_modding::host::FeatureOffer { id: "palmont".to_owned(), name: "Palmont".to_owned(), on }
}

fn table(path: &Path) -> Result<toml::Table> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    text.parse().context("the config file is not valid TOML")
}

/// Carbon's own drawing of its city's roads, for the maps. Without it they are drawn from the road network.
pub fn road_picture() -> Option<RoadPicture> {
    let read = || -> Result<Option<RoadPicture>> {
        open_install(CarbonCity::load().install().as_deref())?.map(|carbon| RoadPicture::load(&carbon)).transpose()
    };
    read().unwrap_or_else(|e| {
        log::warn!("the maps show the network's roads in place of Carbon's own drawing: {e:#}");
        None
    })
}

/// Whether the world that is loaded has the city in it.
static JOINED: AtomicBool = AtomicBool::new(false);

pub fn joined() -> bool {
    JOINED.load(Ordering::Relaxed)
}

pub fn set_joined(joined: bool) {
    JOINED.store(joined, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_is_kept_beside_the_other_settings() {
        let dir = std::env::temp_dir().join(format!("nfsmw-carbon-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "game_dir = \"example\"\n").unwrap();
        assert_eq!(CarbonCity::read(&path), CarbonCity::default());
        let choice = CarbonCity { enabled: true, folder: "\"some folder\"".into() };
        choice.write(&path).unwrap();
        assert_eq!(CarbonCity::read(&path), choice);
        assert_eq!(choice.install(), Some(PathBuf::from("some folder")));
        assert_eq!(table(&path).unwrap()["game_dir"].as_str(), Some("example"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_city_that_is_off_or_has_no_folder_is_not_joined() {
        assert_eq!(CarbonCity { enabled: false, folder: "x".into() }.install(), None);
        assert_eq!(CarbonCity { enabled: true, folder: " ".into() }.install(), None);
    }
}

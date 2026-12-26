//! The races of Palmont, NFS: Carbon's city (`docs/specs/carbon-races.md`): joined to the game's own when the player has the
//! city, and named in the rewrite's own words, as the game's language table has no names for them.

use std::sync::Arc;

use anyhow::Result;
use nfsmw_data::gameplay::GameplayData;
use nfsmw_data::world::carbon::{CityRaces, REGION, SPEC, open_install};

use crate::carbon_city::CarbonCity;
use crate::i18n::{self, Args};

pub mod drivers;
pub mod mail;
pub mod progress;
pub mod street;

/// Whether the next world that loads is meant to have the city in it.
pub fn wanted() -> bool {
    std::env::var_os(SPEC.env_var).is_some_and(|folder| !folder.is_empty()) || CarbonCity::load().install().is_some()
}

/// `data` with the races of Palmont after its own; `data` itself without Carbon or when its races do not read.
pub fn with_races(data: Arc<GameplayData>) -> Arc<GameplayData> {
    match read() {
        Ok(Some(races)) => Arc::new(races.join(&data)),
        Ok(None) => data,
        Err(e) => {
            log::warn!("Palmont has no races: {e:#}");
            data
        }
    }
}

fn read() -> Result<Option<Arc<CityRaces>>> {
    open_install(CarbonCity::load().install().as_deref())?.map(|dir| CityRaces::cached(&dir)).transpose()
}

/// Whether the race with this event id is one of Palmont's.
pub fn is_ours(event: &str) -> bool {
    event.strip_prefix(REGION).is_some_and(|rest| rest.starts_with('.'))
}

/// The name of the race with this event id (`palmont.2.1.1`); `None` for the game's own races and those without a name.
pub fn track_name(event: &str) -> Option<String> {
    let name = match event.strip_prefix(REGION)?.strip_prefix('.')? {
        "2.1.1" => "race-track-palmont-2-1-1",
        "3.3.1" => "race-track-palmont-3-3-1",
        "4.2.2" => "race-track-palmont-4-2-2",
        _ => return None,
    };
    Some(i18n::text(name, &Args::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_palmonts_races_have_names_of_ours() {
        assert_eq!(track_name("2.1.1"), None);
        for event in ["palmont.2.1.1", "palmont.3.3.1", "palmont.4.2.2"] {
            let name = track_name(event).unwrap();
            assert!(!name.starts_with("race-track"), "{event} has no name");
        }
    }
}

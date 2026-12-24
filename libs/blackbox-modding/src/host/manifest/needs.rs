//! What a mod needs besides interfaces and other mods: another game's files (`[installs.<id>]`) and parts of the game that can be
//! switched (`[requires] features`), and the mods it cannot run beside (`[conflicts]`) or is better with (`[recommends]`).

use std::collections::BTreeMap;

use serde::Deserialize;

use super::{Dependency, ManifestError, checked_id, dependencies};

/// Another game whose files a mod reads. The player tells the host once where that game is installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallNeed {
    /// The id the host knows the game by.
    pub id: String,
    /// The mod does not load without it. Else the mod loads and does without.
    pub required: bool,
    /// The key of the mod's own configuration that names the folder: the host fills it in when the player's settings for the mod
    /// do not (`bb.config`).
    pub config: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawInstall {
    #[serde(default = "yes")]
    required: bool,
    config: Option<String>,
}

fn yes() -> bool {
    true
}

/// The checked `[installs]` tables.
pub(super) fn installs(raw: BTreeMap<String, RawInstall>) -> Result<Vec<InstallNeed>, ManifestError> {
    let mut out = Vec::with_capacity(raw.len());
    for (id, need) in raw {
        let id = checked_id(&id)?;
        if let Some(key) = need.config.as_ref().filter(|key| !super::super::options::is_plain_id(key)) {
            return Err(ManifestError::InvalidInstall { id, key: key.clone() });
        }
        out.push(InstallNeed { id, required: need.required, config: need.config });
    }
    Ok(out)
}

/// The checked list of feature ids, each once.
pub(super) fn features(raw: Vec<String>) -> Result<Vec<String>, ManifestError> {
    let mut out = raw.iter().map(|id| checked_id(id)).collect::<Result<Vec<_>, _>>()?;
    out.sort();
    out.dedup();
    Ok(out)
}

/// The mods of a `[conflicts]` or `[recommends]` table, with the versions meant.
pub(super) fn others(own_id: &str, raw: BTreeMap<String, String>) -> Result<Vec<Dependency>, ManifestError> {
    dependencies(own_id, raw)
}

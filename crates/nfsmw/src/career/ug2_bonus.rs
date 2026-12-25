//! The cash bonus for having played Need for Speed Underground 2 (`docs/specs/career-flow.md` section 3): the first profile
//! gets it when that game's save folder is there. The option `ug2_bonus` pays it to any career, once.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use nfsmw_career::settings::{Flags, UG2_BONUS_CASH};

use super::{Career, ProfileDir};

/// The game string of the notice that the bonus was paid.
pub const MESSAGE: u32 = 0xc5e2_beac;
/// The folder Underground 2 keeps its profiles in, under the local application data folder.
const FOLDER: &str = "NFS Underground 2";

/// True when a career made now in `profiles` gets the bonus: it is the first one, and there is a save of Underground 2.
pub fn due_to_new(profiles: &ProfileDir) -> bool {
    profiles.aliases().is_empty() && folder(std::env::var_os("LOCALAPPDATA")).is_some_and(|dir| has_save(&dir))
}

/// The save folder of Underground 2 under the local application data folder `local`.
fn folder(local: Option<OsString>) -> Option<PathBuf> {
    local.filter(|local| !local.is_empty()).map(|local| PathBuf::from(local).join(FOLDER))
}

/// The original wants anything at all in the folder, not a certain file.
fn has_save(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_some())
}

/// True when `career` has had the bonus.
pub fn paid(career: &Career) -> bool {
    career.settings.flags.contains(Flags::UG2_PROMPT_SHOWN)
}

/// Pays the bonus to a career that has not had it. `true` when it was paid.
pub fn pay(career: &mut Career) -> bool {
    if paid(career) {
        return false;
    }
    career.settings.add_cash(UG2_BONUS_CASH);
    career.settings.flags.insert(Flags::UG2_PROMPT_SHOWN);
    log::info!("career: the Underground 2 bonus was paid to {}", career.alias);
    true
}

#[cfg(test)]
#[path = "ug2_bonus_tests.rs"]
mod tests;

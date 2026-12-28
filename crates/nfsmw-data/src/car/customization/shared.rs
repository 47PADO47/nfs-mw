//! The one parts inventory a session shares. Reading it walks every shared part folder and decal texture of the
//! install, and none of that depends on the car being looked at.

use std::sync::{Arc, Mutex, PoisonError};

use anyhow::Result;
use game_install::GameDir;

use super::Inventory;
use crate::car::CarTables;

static SHARED: Mutex<Option<Arc<Inventory>>> = Mutex::new(None);

impl Inventory {
    /// The inventory for the current car tables of `dir`, read when it is first asked for and again after the tables
    /// change: another install, or a mod car published since. A caller that arrives during the read waits for it.
    pub fn shared(dir: &GameDir) -> Result<Arc<Self>> {
        let tables = CarTables::load(dir)?;
        let mut shared = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = shared.as_ref().filter(|known| known.tables.is_same_read(&tables)) {
            return Ok(Arc::clone(known));
        }
        let inventory = Arc::new(Self::read(dir, tables)?);
        *shared = Some(Arc::clone(&inventory));
        Ok(inventory)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs NFSMW_GAME_DIR"]
    fn installed_inventory_is_read_once_for_the_same_tables() {
        let dir = GameDir::open(std::env::var("NFSMW_GAME_DIR").unwrap()).unwrap();
        let first = Inventory::shared(&dir).unwrap();
        assert!(Arc::ptr_eq(&first, &Inventory::shared(&dir).unwrap()));
        assert!(first.catalog(&dir, "COBALTSS").is_ok());
    }
}

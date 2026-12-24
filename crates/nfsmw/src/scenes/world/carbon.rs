//! Joining Carbon's city to Rockport when the player has pointed the game at a Carbon install
//! (`docs/specs/carbon-world.md`).

use std::sync::Arc;

use anyhow::Result;
use nfsmw_data::world::WorldIndex;
use nfsmw_data::world::carbon::{CarbonCity, CarbonSections, open_install};

/// `index` with Carbon's city in it and what reads the city's sections, or `index` as it is when there is no Carbon install
/// to read. A failure is logged and leaves Rockport alone.
pub fn join(index: WorldIndex) -> (WorldIndex, Option<Arc<CarbonSections>>) {
    crate::carbon_city::set_joined(false);
    let city = match read() {
        Ok(Some(city)) => city,
        Ok(None) => return (index, None),
        Err(e) => {
            log::error!("Carbon's city is not joined: {e:#}");
            return (index, None);
        }
    };
    let mut both = index.clone();
    match both.join(city) {
        Ok(sections) => {
            crate::carbon_city::set_joined(true);
            (both, Some(Arc::new(sections)))
        }
        Err(e) => {
            log::error!("Carbon's city is not joined: {e:#}");
            (index, None)
        }
    }
}

fn read() -> Result<Option<CarbonCity>> {
    let choice = crate::carbon_city::CarbonCity::load();
    open_install(choice.install().as_deref())?.map(|dir| CarbonCity::load(&dir)).transpose()
}

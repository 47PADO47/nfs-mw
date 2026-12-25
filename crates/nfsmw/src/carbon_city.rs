//! NFS: Carbon's city in the game: whether the world that is loaded has it, and its drawing for the maps. The player's choice is in
//! `nfsmw_config::carbon_city`, since the launcher and the mod manager read it too.

use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::Result;
pub use nfsmw_config::carbon_city::CarbonCity;
use nfsmw_data::world::carbon::{RoadPicture, open_install};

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

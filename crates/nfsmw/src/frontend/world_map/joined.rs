//! The world map of a world with NFS: Carbon's city joined to Rockport (`docs/specs/carbon-map.md`): the picture that
//! holds both cities (`hud/joined_map`), its calibration for the blips and the cars, the home view on the player's city,
//! and a GPS route to any place clicked, since the other city has no blips. Rockport alone keeps its own map.

use nfsmw_career::regions::MapVariant;

use super::camera::Home;
use super::{Camera, WorldMapOverlay};
use crate::hud::joined_map::layout;

/// Turns the freshly opened map into the joined world's, when its picture for `variant` is made and no race shows its
/// own picture. `player` is where the player's car is.
pub fn open(overlay: &mut WorldMapOverlay, variant: MapVariant, race: bool, player: Option<[f32; 2]>) {
    if race {
        return;
    }
    let Some(map) = crate::hud::joined_map::current() else { return };
    let Some(picture) = map.world_picture(variant) else { return };
    overlay.calibration = Some(map.world);
    overlay.joined_picture = Some(picture);
    let (scale, centre) = map.home(player);
    overlay.session.camera = Camera::home(Home { scale, centre });
    overlay.session.free_pick = true;
}

/// The world place at `map` (picture units), when the map has a calibration.
pub fn place(overlay: &WorldMapOverlay, map: [f32; 2]) -> Option<[f32; 2]> {
    overlay.calibration.map(|calibration| layout::to_world(&calibration, map))
}

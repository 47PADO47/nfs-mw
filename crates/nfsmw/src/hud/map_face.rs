//! The game's minimap for a look with a frame of its own. The Custom look shows the original's map and icons in its round
//! face (`ui/theme/custom/map/game.rs`): the picture is the one the Original look has now (the stage's, the race's or the
//! joined world's), the icons and the arrow are the objects the HUD places every frame. A [`MapFace`] says where those lie
//! in the HUD's tree and how large they are, so the look only has to move them.

use std::sync::Arc;

use glam::Vec2;
use nfsmw_data::minimap::GRID;

use super::MapPicture;

/// The radius of the original's round window, HUD units (`docs/specs/hud-minimap.md` section 5).
pub const WINDOW: f32 = 63.0;

/// Where the game's minimap is in the frame's HUD tree, and what it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct MapFace {
    pub picture: Arc<MapPicture>,
    /// The middle of the round window in the HUD's tree: the car's place on the map.
    pub centre: Vec2,
    /// How large one HUD unit is in the tree.
    pub unit: f32,
    /// How far the player zoomed in: 1 is the original's scale.
    pub zoom: f32,
}

impl MapFace {
    /// The face of `picture` for a window at `centre` (HUD units), placed as the viewport places the HUD's left side: moved
    /// out by `placement`'s offset, then scaled.
    pub(super) fn new(picture: Arc<MapPicture>, centre: [f32; 2], placement: (f32, f32), zoom: f32) -> Self {
        let (scale, offset) = placement;
        Self { picture, centre: Vec2::new(centre[0] - offset, centre[1]) * scale, unit: scale, zoom }
    }

    /// How far the window shows from the car, metres.
    pub fn reach_m(&self) -> f32 {
        let across = self.picture.tiles_per_side() as f32 * GRID.tile_size;
        WINDOW * self.picture.calibration().width / across / self.zoom.max(0.01)
    }
}

#[cfg(test)]
mod tests {
    use blackbox_minimap::Calibration;

    use super::*;

    const CITY: Calibration = Calibration { origin: [-1224.8894, -1591.1449], width: 6659.332 };

    #[test]
    fn the_window_shows_as_far_as_the_original_and_less_when_zoomed_in() {
        let face = |zoom| MapFace::new(Arc::new(MapPicture::new("MINI_MAP", CITY)), [-221.0, 139.0], (1.0, 0.0), zoom);
        assert!((face(1.0).reach_m() - 409.7).abs() < 0.1, "{}", face(1.0).reach_m());
        assert!((face(2.0).reach_m() - 204.85).abs() < 0.1);
    }

    #[test]
    fn a_wide_screen_moves_the_window_out_with_the_huds_left_side() {
        let face = MapFace::new(Arc::new(MapPicture::new("MINI_MAP", CITY)), [-221.0, 139.0], (0.5, 120.0), 1.0);
        assert_eq!((face.centre, face.unit), (Vec2::new(-170.5, 69.5), 0.5));
    }
}

//! A map picture: the tiles of a minimap file and where the picture lies in the world (`docs/formats/minimap.md`). The
//! Original and Remastered looks move the game's own pieces over these tiles; the Custom look draws the tiles itself, as they
//! are in the corner and redrawn (`map_ink`) on the screen, so it needs their texture keys and the calibration.

use blackbox_feng::fe_hash_upper;
use blackbox_minimap::{Calibration, tile_name};

/// The tiles of one map file and its calibration. The HUD plugin builds one when the file changes and shares it.
#[derive(Debug, Clone, PartialEq)]
pub struct MapPicture {
    stem: String,
    calibration: Calibration,
    /// Tiles along a side: 8 for the game's own files.
    side: i32,
    /// The texture key of each tile, numbered along the rows from the top left. `None` for a tile with nothing on it.
    tiles: Vec<Option<u32>>,
}

impl MapPicture {
    /// The picture of the map file `stem` (upper case, `MINI_MAP`) placed by `calibration`.
    #[cfg(test)]
    pub fn new(stem: &str, calibration: Calibration) -> Self {
        Self::with_side(stem, calibration, nfsmw_data::minimap::GRID.tiles_per_side)
    }

    /// The picture of `side` x `side` tiles named after `stem`, placed by `calibration` (a joined world's own).
    pub fn with_side(stem: &str, calibration: Calibration, side: i32) -> Self {
        let tiles = (0..side * side).map(|number| Some(fe_hash_upper(&tile_name(stem, number)))).collect();
        Self { stem: stem.to_owned(), calibration, side, tiles }
    }

    /// This picture with other textures for its tiles, in the same order.
    pub fn with_tiles(&self, tiles: Vec<Option<u32>>) -> Self {
        Self { tiles, ..self.clone() }
    }

    /// The map file's stem.
    pub fn stem(&self) -> &str {
        &self.stem
    }

    /// Where the picture lies in the world.
    pub fn calibration(&self) -> Calibration {
        self.calibration
    }

    /// How many tiles the picture is wide and high.
    pub fn tiles_per_side(&self) -> i32 {
        self.side
    }

    /// The texture key of the tile in `column` and `row` (from the top left), or `None` outside the picture
    /// and where nothing is drawn.
    pub fn tile(&self, column: i32, row: i32) -> Option<u32> {
        let side = self.side;
        if !(0..side).contains(&column) || !(0..side).contains(&row) {
            return None;
        }
        self.tiles.get((row * side + column) as usize).copied().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CITY: Calibration = Calibration { origin: [-1224.8894, -1591.1449], width: 6659.332 };

    #[test]
    fn tiles_are_named_after_the_file_and_counted_along_the_rows() {
        let picture = MapPicture::new("MINI_MAP", CITY);
        assert_eq!(picture.tile(0, 0), Some(fe_hash_upper("MINI_MAP_CHOP0")));
        assert_eq!(picture.tile(7, 0), Some(fe_hash_upper("MINI_MAP_CHOP7")));
        assert_eq!(picture.tile(0, 1), Some(fe_hash_upper("MINI_MAP_CHOP8")));
        assert_eq!(picture.tile(7, 7), Some(fe_hash_upper("MINI_MAP_CHOP63")));
    }

    #[test]
    fn a_tile_outside_the_picture_has_no_key() {
        let picture = MapPicture::new("MINI_MAP", CITY);
        for (column, row) in [(-1, 0), (0, -1), (8, 0), (0, 8)] {
            assert_eq!(picture.tile(column, row), None);
        }
        assert_eq!((picture.stem(), picture.calibration()), ("MINI_MAP", CITY));
    }
}

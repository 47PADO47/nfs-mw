//! The Custom on-screen map's drawing: the game's own minimap tiles, redrawn in the look (`docs/formats/minimap.md`, "The Custom
//! look"). The roads stand out of the grey ground, white on a dark edge, the water keeps its blue and the ground is left
//! clear, so the map can lie on a panel or straight over the world. Everything is read off the tiles in use, so a pack
//! of upscaled tiles and a joined world's own map come along by themselves.
//!
//! A map is redrawn once, on a worker thread, and kept: the career stage's map, and the joined world's while there is
//! one. Until it is ready there is no picture, and the map draws the road network's lines.

mod ink;
mod plates;

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};

use blackbox_tpk::Texture;

use super::MapPicture;
use super::joined_map::{self, JoinedMap};
use super::minimap::MinimapBinding;
use crate::settings::hud::MapMode;
use crate::ui::UiAssets;

/// A redrawn map on its way from the worker: the textures and where they lie.
struct Redrawn {
    picture: MapPicture,
    textures: Vec<Texture>,
}

enum Drawing {
    /// Behind a lock only so the HUD resource is `Sync`; the HUD system is its one user.
    Working(Mutex<Receiver<Option<Redrawn>>>),
    Ready(Arc<MapPicture>, Vec<u32>),
    /// The tiles held nothing to draw.
    Blank,
}

struct Map {
    source: MapPicture,
    drawing: Drawing,
}

/// The maps redrawn so far.
#[derive(Default)]
pub struct InkedMaps {
    maps: Vec<Map>,
    /// The picture the map shown last was made from.
    shown: Option<MapPicture>,
    /// Whether the on-screen map was asked for.
    asked: bool,
}

impl InkedMaps {
    /// Whether the redrawn map is needed: from the first time the on-screen map is `mode` on. The minimap shows the game's
    /// own tiles.
    pub fn wanted(&mut self, mode: MapMode) -> bool {
        self.asked |= matches!(mode, MapMode::Centered | MapMode::Expanded);
        self.asked
    }

    /// The redrawn map for the place the car is at: the joined world's own where `minimap` shows that, else the career
    /// stage's map `stage`. A race's own tiles are not used: they show less of the city, and the Custom map draws the
    /// race's route itself. `None` while the map is made.
    pub fn show(
        &mut self,
        minimap: &MinimapBinding,
        stage: &str,
        joined: Option<&JoinedMap>,
        assets: &Arc<UiAssets>,
    ) -> Option<Arc<MapPicture>> {
        let city = joined.map(|map| MapPicture::with_side(joined_map::STEM, map.extra.calibration, map.extra.side));
        match &city {
            // Made ahead, so it is there when the car crosses over.
            Some(city) => self.prepare(city, assets),
            None => self.release(joined_map::STEM, assets),
        }
        let crossed = minimap.stem() == joined_map::STEM;
        let stem = match crossed {
            true => joined_map::STEM,
            false => stage,
        };
        if self.shown.as_ref().is_none_or(|shown| shown.stem() != stem) {
            let (calibration, side) = minimap.home();
            self.shown = city.filter(|_| crossed).or_else(|| Some(MapPicture::with_side(stem, calibration, side)));
        }
        let shown = self.shown.clone()?;
        self.of(&shown, assets)
    }

    /// The redrawn map of `source`, or `None` while it is made. The first call for a map starts it.
    pub fn of(&mut self, source: &MapPicture, assets: &Arc<UiAssets>) -> Option<Arc<MapPicture>> {
        self.prepare(source, assets);
        let map = self.maps.iter_mut().find(|map| map.source == *source)?;
        map.finish(assets);
        match &map.drawing {
            Drawing::Ready(picture, _) => Some(picture.clone()),
            Drawing::Working(_) | Drawing::Blank => None,
        }
    }

    /// Starts redrawing `source` if that has not been done.
    pub fn prepare(&mut self, source: &MapPicture, assets: &Arc<UiAssets>) {
        if self.maps.iter().any(|map| map.source == *source) {
            return;
        }
        self.maps.push(Map { source: source.clone(), drawing: start(source.clone(), assets.clone()) });
    }

    /// Drops the maps of the file `stem`: its tiles are gone.
    pub fn release(&mut self, stem: &str, assets: &UiAssets) {
        if self.shown.as_ref().is_some_and(|shown| shown.stem() == stem) {
            self.shown = None;
        }
        for map in self.maps.extract_if(.., |map| map.source.stem() == stem) {
            if let Drawing::Ready(_, keys) = map.drawing {
                assets.remove_textures(&keys);
            }
        }
    }
}

impl Map {
    /// Takes the worker's result, once it is there.
    fn finish(&mut self, assets: &UiAssets) {
        let Drawing::Working(receive) = &self.drawing else { return };
        let redrawn = match receive.lock().unwrap_or_else(|e| e.into_inner()).try_recv() {
            Ok(redrawn) => redrawn,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => None,
        };
        let Some(redrawn) = redrawn else {
            self.drawing = Drawing::Blank;
            return;
        };
        let keys = redrawn.textures.iter().map(|texture| texture.name_hash).collect();
        assets.add_textures(redrawn.textures);
        self.drawing = Drawing::Ready(Arc::new(redrawn.picture), keys);
    }
}

/// Redraws `source` on a thread of its own.
fn start(source: MapPicture, assets: Arc<UiAssets>) -> Drawing {
    let (send, receive) = channel();
    let spawned = std::thread::Builder::new().name("map-ink".into()).spawn(move || {
        let started = std::time::Instant::now();
        let redrawn = redraw(&source, |key| assets.image(key));
        let tiles = redrawn.as_ref().map_or(0, |redrawn| redrawn.textures.len());
        log::info!("map: {} redrawn in {:.1} s, {tiles} tiles", source.stem(), started.elapsed().as_secs_f32());
        // The receiver is gone when the map was released before it was done.
        let _ = send.send(redrawn);
    });
    if let Err(e) = spawned {
        log::warn!("map: no thread to redraw it: {e}");
        return Drawing::Blank;
    }
    Drawing::Working(Mutex::new(receive))
}

/// The tiles of `source` redrawn, read with `image`. `None` when they hold no road.
fn redraw(source: &MapPicture, image: impl Fn(u32) -> Option<crate::ui::assets::Image>) -> Option<Redrawn> {
    let side = source.tiles_per_side();
    let images = (0..side * side).map(|n| source.tile(n % side, n / side).and_then(&image)).collect();
    let plates = plates::Plates::new(images, side);
    let levels = plates.levels()?;
    let metres = source.calibration().width / side as f32;
    let mut textures = Vec::new();
    let mut keys = Vec::new();
    for n in 0..side * side {
        let name = format!("{}_INK{n}", source.stem());
        let texture = ink::tile(&plates, (n % side, n / side), levels, metres).map(|tile| ink::texture(&name, tile));
        keys.push(texture.as_ref().map(|texture| texture.name_hash));
        textures.extend(texture);
    }
    Some(Redrawn { picture: source.with_tiles(keys), textures })
}

#[cfg(test)]
mod tests;

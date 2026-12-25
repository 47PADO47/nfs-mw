//! Making the pictures of a joined world, on a worker thread: the extra minimap tiles, and the world map pictures with
//! Rockport's own picture in its place and the rest drawn round it. They are as sharp as the pictures of Rockport that are
//! installed, which may be a mod's.

use std::sync::atomic::{AtomicUsize, Ordering};

use blackbox_feng::{fe_hash_upper, resource_handle};
use blackbox_minimap::{Calibration, tile_name};
use blackbox_tpk::{Level, PixelFormat, Texture, TextureSource, full_mip_count};
use nfsmw_career::regions::MapVariant;
use nfsmw_data::world::carbon::RoadPicture;

use super::drawing::Drawing;
use super::home::{Home, Picture};
use super::land::Land;
use super::layout::{self, Square};
use super::look::Look;
use crate::hud::MapRoads;
use crate::ui::UiAssets;

/// The stem of the extra minimap tiles: `MINI_MAP_JOINED_CHOP<n>`.
pub const STEM: &str = "MINI_MAP_JOINED";
/// The least and the most pixels of an extra tile along a side. The HUD draws a tile far larger than the game's 128 pixels.
const TILE_PIXELS: [u32; 2] = [256, 512];
/// The side of a tile with nothing but the open sea. A smaller one would do for its one colour, but its soft edge is as wide
/// as half a pixel, which showed as a dark corner of the map.
const PLAIN_PIXELS: u32 = 128;
/// The largest world map picture, pixels along a side.
const MAX_WORLD_PIXELS: f32 = 6144.0;
/// The additive blend of the game's minimap tiles.
const ADDITIVE: u8 = 2;
/// The threads that draw.
const THREADS: usize = 3;

/// The world map picture of a career stage's map with the other city on it: `TRACK_MAP_JOINED`.
pub fn world_name(variant: MapVariant) -> String {
    format!("{}_JOINED", variant.world_map_texture())
}

/// Everything made for one joined network.
pub struct Built {
    /// Rockport's minimap picture, and the extra one.
    pub rockport: Calibration,
    pub extra: Square,
    /// The world map's square, and the variants that have a picture of it.
    pub world: Calibration,
    pub variants: Vec<MapVariant>,
    /// The textures made, to add to the UI assets.
    pub textures: Vec<Texture>,
}

/// The UI texture `key`, decoded, and the blend it is drawn with.
fn read_picture(assets: &UiAssets, key: u32) -> Option<(Picture, u8)> {
    let image = assets.image(key)?;
    Some((Picture { width: image.width, height: image.height, rgba: image.rgba }, image.blend))
}

/// Rockport's minimap in one picture. Its tiles may differ in size; one that is missing stays black.
fn read_minimap(assets: &UiAssets, side: i32) -> Option<Picture> {
    let tiles: Vec<_> =
        (0..side * side).map(|n| read_picture(assets, fe_hash_upper(&tile_name("MINI_MAP", n)))).collect();
    let tile = tiles.iter().flatten().map(|(tile, _)| tile.width).max()?;
    let width = tile * side as u32;
    let mut whole = Picture { width, height: width, rgba: [0, 0, 0, 255].repeat((width * width) as usize) };
    for (n, (from, _)) in (0u32..).zip(&tiles).filter_map(|(n, from)| Some((n, from.as_ref()?))) {
        let (left, top) = (n % side as u32 * tile, n / side as u32 * tile);
        for y in 0..tile {
            let row = y * from.height / tile * from.width;
            for x in 0..tile {
                let source = ((row + x * from.width / tile) * 4) as usize;
                let to = (((top + y) * width + left + x) * 4) as usize;
                whole.rgba[to..to + 3].copy_from_slice(&from.rgba[source..source + 3]);
            }
        }
    }
    Some(whole)
}

/// Makes the pictures. `None` when no road lies off Rockport's picture, or the roads reach too far for one. `city` is
/// Carbon's own drawing of its roads; without it they are drawn from the network.
pub fn build(
    roads: &MapRoads,
    city: Option<&RoadPicture>,
    rockport: Calibration,
    side: i32,
    assets: &UiAssets,
) -> Option<Built> {
    let points = roads.roads().iter().flat_map(|road| &road.points);
    let bounds = layout::outside_box(&rockport, points)?;
    let Some(extra) = layout::extra_square(&rockport, side, bounds) else {
        log::warn!("joined map: the roads off Rockport's picture reach too far ({bounds:?})");
        return None;
    };
    let world = layout::world_square(&rockport, &extra.calibration);
    let drawing = |picture: Option<&Picture>| {
        let look = picture.map(|picture| Look::of(&picture.rgba)).unwrap_or_default();
        log::info!("joined map: the look of Rockport's picture is {look:?}");
        let high = [world.origin[0] + world.width, world.origin[1] + world.width];
        let grain = picture.map_or(Land::GRAIN, |picture| picture.grain(&rockport));
        Drawing::new(roads, city, &rockport, [world.origin, high], (look, grain))
    };
    let minimap = read_minimap(assets, side);
    let mut textures = extra_tiles(&drawing(minimap.as_ref()), &extra, minimap.as_ref(), (rockport, side));
    drop(minimap);
    let pictures = [MapVariant::Full, MapVariant::Unlock1, MapVariant::Unlock2].map(|variant| {
        read_picture(assets, resource_handle(variant.world_map_texture())).map(|picture| (variant, picture))
    });
    let pictures: Vec<_> = pictures.into_iter().flatten().collect();
    // The later stages' picture is the one with nothing dimmed.
    let drawing = drawing(pictures.first().map(|(_, (picture, _))| picture));
    let made = pictures.iter().filter_map(|(variant, (picture, blend))| {
        Some((*variant, world_picture(&world_name(*variant), (picture, *blend), &drawing, (rockport, world))?))
    });
    let (variants, made): (Vec<_>, Vec<_>) = made.unzip();
    textures.extend(made);
    Some(Built { rockport, extra, world, variants, textures })
}

/// The extra minimap's tiles, numbered along the rows from the top left.
fn extra_tiles(
    drawing: &Drawing,
    extra: &Square,
    minimap: Option<&Picture>,
    (rockport, side): (Calibration, i32),
) -> Vec<Texture> {
    let home = minimap.and_then(|picture| Home::new(picture, rockport, drawing.look()));
    let pixels = minimap.map_or(0, |picture| picture.width / side as u32).clamp(TILE_PIXELS[0], TILE_PIXELS[1]);
    let tile = |n: usize| {
        let name = tile_name(STEM, n as i32);
        let rgba = drawing.paint(layout::tile(extra, n as i32), pixels, home.as_ref());
        match drawing.is_open_sea(&rgba) {
            true => encode(&name, PLAIN_PIXELS, rgba[..4].repeat((PLAIN_PIXELS * PLAIN_PIXELS) as usize), ADDITIVE),
            false => encode(&name, pixels, rgba, ADDITIVE),
        }
    };
    shared((extra.side * extra.side) as usize, tile).into_iter().flatten().collect()
}

/// The world map picture `name`: `picture` (Rockport's, placed by `rockport`) inside the square `world`, and the rest
/// round it.
fn world_picture(
    name: &str,
    (picture, blend): (&Picture, u8),
    drawing: &Drawing,
    (rockport, world): (Calibration, Calibration),
) -> Option<Texture> {
    let home = Home::new(picture, rockport, drawing.look())?;
    let pixels = (picture.width as f32 * world.width / rockport.width).min(MAX_WORLD_PIXELS) as u32 / 4 * 4;
    let bands = pixels.div_ceil(BAND);
    let band =
        |n: usize| drawing.paint_rows(world, pixels, n as u32 * BAND..((n as u32 + 1) * BAND).min(pixels), Some(&home));
    encode(name, pixels, shared(bands as usize, band).concat(), blend)
}

/// The rows of a world map picture that are drawn at a time.
const BAND: u32 = 256;

/// What `make` gives each number below `count`, made on [`THREADS`] threads.
fn shared<T: Send>(count: usize, make: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut made = Vec::new();
        loop {
            let n = next.fetch_add(1, Ordering::Relaxed);
            if n >= count {
                return made;
            }
            made.push((n, make(n)));
        }
    };
    let mut all: Vec<(usize, T)> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..THREADS).map(|_| scope.spawn(work)).collect();
        threads.into_iter().flat_map(|thread| thread.join().unwrap_or_default()).collect()
    });
    all.sort_by_key(|(n, _)| *n);
    all.into_iter().map(|(_, made)| made).collect()
}

/// A square RGBA picture as a UI texture named `name` (DXT1, or DXT5 where it is not opaque), with every mip level.
fn encode(name: &str, pixels: u32, rgba: Vec<u8>, blend: u8) -> Option<Texture> {
    let opaque = rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
    let format = match opaque {
        true => PixelFormat::Dxt1,
        false => PixelFormat::Dxt5,
    };
    let level = Level { width: pixels, height: pixels, rgba };
    let source = TextureSource::from_rgba(name, level, format, full_mip_count(pixels, pixels))?;
    let mut texture = source.into_texture();
    texture.name_hash = fe_hash_upper(name);
    texture.alpha_blend = blend;
    Some(texture)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_threads_share_comes_back_in_order() {
        assert_eq!(shared(50, |n| n * 2), (0..50).map(|n| n * 2).collect::<Vec<_>>());
    }

    #[test]
    fn the_textures_are_found_by_the_names_the_hud_hashes() {
        let texture = encode("MINI_MAP_JOINED_CHOP3", 4, vec![9; 64], ADDITIVE).unwrap();
        assert_eq!(texture.name_hash, fe_hash_upper(&tile_name(STEM, 3)));
        assert_eq!((texture.format, texture.alpha_blend), (PixelFormat::Dxt5, ADDITIVE));
        let opaque = encode("X", 4, [9, 9, 9, 255].repeat(16), 1).unwrap();
        assert_eq!(opaque.format, PixelFormat::Dxt1);
        assert_eq!(world_name(MapVariant::Full), "TRACK_MAP_JOINED");
        assert_eq!(resource_handle("TRACK_MAP_JOINED.tga"), fe_hash_upper("TRACK_MAP_JOINED"));
    }
}

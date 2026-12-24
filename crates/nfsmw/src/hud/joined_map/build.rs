//! Making the pictures of a joined world, on a worker thread: the extra minimap tiles, and the world map pictures with
//! Rockport's own picture in its place and the other roads painted round it.

use blackbox_feng::{fe_hash_upper, resource_handle};
use blackbox_minimap::{Calibration, tile_name};
use blackbox_tpk::{Level, PixelFormat, Texture, TextureSource, full_mip_count};
use nfsmw_career::regions::MapVariant;

use super::layout::{self, Square};
use super::raster::{Canvas, Look};
use crate::hud::MapRoads;
use crate::ui::UiAssets;

/// The stem of the extra minimap tiles: `MINI_MAP_JOINED_CHOP<n>`.
pub const STEM: &str = "MINI_MAP_JOINED";
/// The pixels of an extra tile along a side: twice the game's, as the HUD draws a tile far larger than 128 pixels now.
pub const TILE_PIXELS: u32 = 256;
/// The side of a tile with no road on it. A smaller one would do for its one colour, but its soft edge is as wide as half a
/// pixel, which showed as a dark corner of the map.
const PLAIN_PIXELS: u32 = 128;
/// The largest world map picture, pixels along a side.
const MAX_WORLD_PIXELS: f32 = 4096.0;
/// The additive blend of the game's minimap tiles.
const ADDITIVE: u8 = 2;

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

/// A decoded picture: straight RGBA rows and the blend it is drawn with.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub blend: u8,
}

/// The UI texture `key`, decoded.
fn read_picture(assets: &UiAssets, key: u32) -> Option<Picture> {
    let image = assets.image(key)?;
    Some(Picture { width: image.width, height: image.height, rgba: image.rgba, blend: image.blend })
}

/// Makes the pictures. `None` when no road lies off Rockport's picture, or the roads reach too far for one.
pub fn build(roads: &MapRoads, rockport: Calibration, side: i32, assets: &UiAssets) -> Option<Built> {
    let points = roads.roads().iter().flat_map(|road| &road.points);
    let bounds = layout::outside_box(&rockport, points)?;
    let Some(extra) = layout::extra_square(&rockport, side, bounds) else {
        log::warn!("joined map: the roads off Rockport's picture reach too far ({bounds:?})");
        return None;
    };
    let world = layout::world_square(&rockport, &extra.calibration);
    let tiles: Vec<Picture> =
        (0..side * side).filter_map(|n| read_picture(assets, fe_hash_upper(&tile_name("MINI_MAP", n)))).collect();
    let look = Look::of(tiles.iter().map(|tile| tile.rgba.as_slice()));
    let mut textures = extra_tiles(roads, &extra, &look);
    let mut variants = Vec::new();
    for variant in [MapVariant::Full, MapVariant::Unlock1, MapVariant::Unlock2] {
        let Some(picture) = read_picture(assets, resource_handle(variant.world_map_texture())) else { continue };
        if let Some(texture) = world_picture(&world_name(variant), &picture, roads, (rockport, world)) {
            textures.push(texture);
            variants.push(variant);
        }
    }
    Some(Built { rockport, extra, world, variants, textures })
}

/// The extra minimap's tiles, numbered along the rows from the top left.
fn extra_tiles(roads: &MapRoads, extra: &Square, look: &Look) -> Vec<Texture> {
    let tile_m = extra.calibration.width / extra.side as f32;
    let (left, top) = (extra.calibration.origin[0], extra.calibration.origin[1] + extra.calibration.width);
    let mut out = Vec::new();
    for n in 0..extra.side * extra.side {
        let (column, row) = (n % extra.side, n / extra.side);
        let area =
            Calibration { origin: [left + column as f32 * tile_m, top - (row + 1) as f32 * tile_m], width: tile_m };
        let centre = layout::centre(&area);
        let ids = roads.near(centre, tile_m * std::f32::consts::FRAC_1_SQRT_2 + super::raster::MAIN_M);
        let mut canvas = Canvas::new(area, TILE_PIXELS, look.ground);
        canvas.paint(roads, Some(&ids), look, &|_| true);
        let name = tile_name(STEM, n);
        let texture = match canvas.is_plain(look.ground) {
            true => encode(&name, PLAIN_PIXELS, look.ground.repeat((PLAIN_PIXELS * PLAIN_PIXELS) as usize), ADDITIVE),
            false => encode(&name, TILE_PIXELS, canvas.rgba, ADDITIVE),
        };
        out.extend(texture);
    }
    out
}

/// The world map picture `name`: `picture` (Rockport's, placed by `rockport`) inside the square `world`, and the roads
/// off it painted in its look.
fn world_picture(
    name: &str,
    picture: &Picture,
    roads: &MapRoads,
    (rockport, world): (Calibration, Calibration),
) -> Option<Texture> {
    if picture.width == 0 || picture.height == 0 {
        return None;
    }
    let pixels = (picture.width as f32 * world.width / rockport.width).min(MAX_WORLD_PIXELS) as u32 / 4 * 4;
    let look = Look::of_shown(&picture.rgba);
    log::info!("joined map: {name} in the look {look:?} (blend {})", picture.blend);
    let mut canvas = Canvas::new(world, pixels, look.ground);
    for y in 0..pixels {
        for x in 0..pixels {
            let [u, v] = rockport.to_map(canvas.to_world(x, y));
            if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
                continue;
            }
            let at = ((y * pixels + x) * 4) as usize;
            canvas.rgba[at..at + 4].copy_from_slice(&sample(picture, [u, v]));
        }
    }
    canvas.paint(roads, None, &look, &|p| !layout::rockport_shows(&rockport, p));
    encode(name, pixels, canvas.rgba, picture.blend)
}

/// `picture` at picture units `at`, between its four nearest pixels.
fn sample(picture: &Picture, [u, v]: [f32; 2]) -> [u8; 4] {
    let (w, h) = (picture.width as f32, picture.height as f32);
    let (x, y) = ((u * w - 0.5).clamp(0.0, w - 1.0), (v * h - 0.5).clamp(0.0, h - 1.0));
    let (x0, y0) = (x.floor() as u32, y.floor() as u32);
    let (x1, y1) = ((x0 + 1).min(picture.width - 1), (y0 + 1).min(picture.height - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let at = |x: u32, y: u32| ((y * picture.width + x) * 4) as usize;
    std::array::from_fn(|i| {
        let p = |x, y| f32::from(picture.rgba[at(x, y) + i]);
        let top = p(x0, y0) + (p(x1, y0) - p(x0, y0)) * fx;
        let bottom = p(x0, y1) + (p(x1, y1) - p(x0, y1)) * fx;
        (top + (bottom - top) * fy).round() as u8
    })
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
    fn a_picture_is_sampled_between_its_pixels() {
        let picture = Picture { width: 2, height: 1, rgba: vec![0, 0, 0, 255, 200, 100, 50, 255], blend: 1 };
        assert_eq!(sample(&picture, [0.0, 0.5]), [0, 0, 0, 255]);
        assert_eq!(sample(&picture, [1.0, 0.5]), [200, 100, 50, 255]);
        assert_eq!(sample(&picture, [0.5, 0.5]), [100, 50, 25, 255]);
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

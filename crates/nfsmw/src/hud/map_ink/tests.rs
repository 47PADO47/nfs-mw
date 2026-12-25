//! Tests on made-up tiles: a road on its black edge comes out white on a dark edge, the ground clear, a bright hill is no
//! road, the water is blue, and a drawing runs on across a tile's side.

use blackbox_minimap::Calibration;
use blackbox_tpk::decode_rgba8;

use super::*;
use crate::ui::assets::Image;

const GROUND: u8 = 50;
const ROAD: u8 = 140;
const SIDE: u32 = 128;

fn source() -> MapPicture {
    MapPicture::with_side("TEST_MAP", Calibration { origin: [0.0, 0.0], width: 1664.0 }, 2)
}

/// A tile painted by `pixel`, additive as the game's are.
fn painted(pixel: impl Fn(u32, u32) -> [u8; 3]) -> Image {
    let all = (0..SIDE * SIDE).flat_map(|i| {
        let [r, g, b] = pixel(i % SIDE, i / SIDE);
        [r, g, b, 255]
    });
    Image { width: SIDE, height: SIDE, rgba: all.collect(), blend: 2 }
}

/// A road from left to right through the middle on its black edge, a bright hill at the top left and water at the bottom.
fn landscape(x: u32, y: u32) -> [u8; 3] {
    match (x, y) {
        (_, 60..=67) => [ROAD; 3],
        (_, 57..=70) => [0; 3],
        (10..=30, 10..=30) => [ROAD + 20; 3],
        (_, 110..) => [10, 40, 90],
        _ => [GROUND; 3],
    }
}

fn drawn(images: impl Fn(u32) -> Option<Image>) -> Redrawn {
    redraw(&source(), images).expect("there are roads")
}

/// The colour at `(x, y)`, in the source's pixels.
fn at(texture: &Texture, x: u32, y: u32) -> [u8; 4] {
    let rgba = decode_rgba8(texture).expect("it decodes");
    let scale = texture.width / SIDE;
    let start = ((y * scale + scale / 2) * texture.width + x * scale + scale / 2) as usize * 4;
    [rgba[start], rgba[start + 1], rgba[start + 2], rgba[start + 3]]
}

#[test]
fn a_road_turns_light_on_a_dark_edge_over_clear_ground() {
    let redrawn = drawn(|_| Some(painted(landscape)));
    let tile = &redrawn.textures[0];
    assert_eq!((tile.width, tile.alpha_blend), (512, 1));
    let road = at(tile, 64, 63);
    assert!(road[..3].iter().all(|c| (180..=210).contains(c)) && road[3] == 255, "the road: {road:?}");
    let edge = at(tile, 64, 59);
    assert!(edge[0] < 40 && edge[3] > 150, "its dark edge: {edge:?}");
    assert_eq!(at(tile, 64, 40)[3], 0, "the ground is clear");
    assert_eq!(at(tile, 20, 20)[3], 0, "a hilltop is no road");
    let water = at(tile, 64, 120);
    assert!(water[2] > water[0] && water[3] > 100, "the water: {water:?}");
}

#[test]
fn a_wide_dark_sea_does_not_pass_for_the_ground() {
    // An upscaled pack's sea is so dark that it is nearly grey.
    let island = |x: u32, y: u32| match (x, y) {
        (_, 80..) => [0, 11, 23],
        (_, 60..=67) => [100; 3],
        (_, 57..=70) => [0; 3],
        (10..=60, 10..=56) => [50; 3],
        _ => [30; 3],
    };
    let first = source().tile(0, 0);
    let redrawn = drawn(|key| {
        let land = Some(key) == first;
        Some(painted(|x, y| if land { island(x, y) } else { [0, 11, 23] }))
    });
    let tile = &redrawn.textures[0];
    assert_eq!(at(tile, 64, 63)[3], 255, "the road");
    assert!(at(tile, 20, 54)[0] < 40, "a hill beside the road is no road");
}

#[test]
fn every_tile_keeps_its_place_and_an_empty_one_has_no_texture() {
    let first = source().tile(0, 0);
    let redrawn = drawn(|key| Some(key).filter(|key| Some(*key) == first).map(|_| painted(landscape)));
    assert_eq!(redrawn.textures.len(), 1);
    assert_eq!(redrawn.picture.tile(0, 0), Some(redrawn.textures[0].name_hash));
    assert_eq!(redrawn.picture.tile(1, 0), None);
    assert_eq!(redrawn.picture.calibration(), source().calibration());
}

#[test]
fn a_drawing_runs_on_across_a_tiles_side() {
    let redrawn = drawn(|_| Some(painted(landscape)));
    for y in [58, 63, 69] {
        let (end, start) = (at(&redrawn.textures[0], 127, y), at(&redrawn.textures[1], 0, y));
        assert_eq!(end, start, "row {y}");
    }
}

#[test]
fn a_map_without_a_road_is_not_drawn() {
    assert!(redraw(&source(), |_| Some(painted(|_, _| [GROUND; 3]))).is_none());
    assert!(redraw(&source(), |_| None).is_none());
}

#[test]
fn a_map_is_made_once_and_dropped_with_its_source() {
    let assets = Arc::new(UiAssets::empty());
    let mut maps = InkedMaps::default();
    // Nothing to read: the worker comes back with nothing, and the map stays blank.
    assert!(maps.of(&source(), &assets).is_none());
    maps.prepare(&source(), &assets);
    assert_eq!(maps.maps.len(), 1);
    maps.release("TEST_MAP", &assets);
    assert!(maps.maps.is_empty());
}

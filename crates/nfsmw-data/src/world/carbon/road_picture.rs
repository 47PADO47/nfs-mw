//! Carbon's own drawing of its city's roads, which its minimap shows (`docs/specs/carbon-map.md`): white on black, with the
//! width of each road, the gap between two carriageways and the edges of a road that passes over another.

use anyhow::{Context, Result, ensure};
use blackbox_hash::bstring_hash;
use blackbox_tpk::{decode_rgba8, read_texture_packs_filtered};
use game_install::GameDir;

use super::OFFSET;

const FILE: &str = "TRACKS/L5RA/MINI_MAP_CASINOTOWN_UNLOCKED.BIN";
/// The names of the tiles go on with their number, along the rows from the top left.
const STEM: &str = "MINI_MAP_CASINOTOWN_UNLOCKED_CHOP";
/// The tiles along a side of the whole picture.
const SIDE: usize = 16;
const TILE_M: f32 = 1000.0;
/// The low corner of the whole picture in Carbon's own map. Measured: with it the drawing lies on the city's road network to
/// within a pixel.
const LOW: [f32; 2] = [-7300.0, -2000.0];
/// The first column and row with the city, and the tiles from there. The other tiles hold Carbon's canyons and test tracks.
const FIRST: [usize; 2] = [7, 9];
const TILES: [usize; 2] = [8, 7];

/// The part of the drawing with the city.
pub struct RoadPicture {
    /// Pixels along a side of a tile.
    tile: usize,
    /// How bright each pixel is, in rows from the top left.
    shown: Vec<u8>,
}

impl RoadPicture {
    /// The metres a pixel of the drawing shows.
    pub const PIXEL_M: f32 = TILE_M / 256.0;

    pub fn load(carbon: &GameDir) -> Result<Self> {
        let path = carbon.resolve(FILE).with_context(|| format!("{FILE} is missing"))?;
        let bytes = std::fs::read(path).with_context(|| format!("reading {FILE}"))?;
        let places: Vec<(u32, [usize; 2])> = (0..TILES[1])
            .flat_map(|row| (0..TILES[0]).map(move |column| [column, row]))
            .map(|[column, row]| {
                let number = (FIRST[1] + row) * SIDE + FIRST[0] + column;
                (bstring_hash(&format!("{STEM}{number}")), [column, row])
            })
            .collect();
        let packs = read_texture_packs_filtered(&bytes, |hash| places.iter().any(|place| place.0 == hash))?;
        let textures: Vec<_> = packs.iter().flat_map(|pack| &pack.textures).collect();
        ensure!(
            textures.len() == places.len(),
            "{FILE} has {} of the city's {} tiles, the first bad one {:?}",
            textures.len(),
            places.len(),
            packs.iter().flat_map(|pack| &pack.failed).next()
        );
        let tile = textures[0].width as usize;
        let across = tile * TILES[0];
        let mut shown = vec![0; across * tile * TILES[1]];
        for texture in textures {
            ensure!(
                texture.width as usize == tile && texture.height as usize == tile,
                "{}: another size",
                texture.name
            );
            let rgba = decode_rgba8(texture).with_context(|| format!("{}: no pixels", texture.name))?;
            let [column, row] =
                places.iter().find(|place| place.0 == texture.name_hash).context("a tile not asked for")?.1;
            for (y, line) in rgba.chunks_exact(tile * 4).enumerate() {
                let start = (row * tile + y) * across + column * tile;
                for (to, pixel) in shown[start..start + tile].iter_mut().zip(line.as_chunks::<4>().0) {
                    *to = pixel[1];
                }
            }
        }
        Ok(Self { tile, shown: soften(&shown, across) })
    }

    /// The low and the high corner of the drawing in the joined world.
    pub fn bounds() -> [[f32; 2]; 2] {
        let left = LOW[0] + FIRST[0] as f32 * TILE_M + OFFSET[0];
        let top = LOW[1] + (SIDE - FIRST[1]) as f32 * TILE_M + OFFSET[1];
        [[left, top - TILES[1] as f32 * TILE_M], [left + TILES[0] as f32 * TILE_M, top]]
    }

    /// How much of a road is drawn at a place of the joined world: 0 to 1, a little past either beside a sharp edge. It
    /// follows a smooth curve through the pixels round the place, so the drawing can be shown larger than it is.
    pub fn road_at(&self, p: [f32; 2]) -> f32 {
        let [low, high] = Self::bounds();
        let per_metre = self.tile as f32 / TILE_M;
        let (x, y) = ((p[0] - low[0]) * per_metre - 0.5, (high[1] - p[1]) * per_metre - 0.5);
        let (left, top) = (x.floor(), y.floor());
        let (across, down) = (curve(x - left), curve(y - top));
        let row = |y: f32| (0..4).map(|i| across[i] * self.pixel(left + i as f32 - 1.0, y)).sum::<f32>();
        (0..4).map(|i| down[i] * row(top + i as f32 - 1.0)).sum()
    }

    fn pixel(&self, x: f32, y: f32) -> f32 {
        let [across, down] = TILES.map(|tiles| (tiles * self.tile) as f32);
        if !(0.0..across).contains(&x) || !(0.0..down).contains(&y) {
            return 0.0;
        }
        f32::from(self.shown[y as usize * across as usize + x as usize]) / 255.0
    }
}

/// A picture `across` pixels wide with its pixels a little mixed with those beside and above them: the stairs of its slanted
/// edges go, which would show where it is drawn larger.
fn soften(shown: &[u8], across: usize) -> Vec<u8> {
    const BESIDE: f32 = 0.15;
    let pass = |from: &[u8], step: usize| -> Vec<u8> {
        let at = |i: Option<usize>, own: u8| f32::from(i.and_then(|i| from.get(i)).copied().unwrap_or(own)) * BESIDE;
        let mixed = from.iter().enumerate().map(|(i, &own)| {
            let beside = at(i.checked_sub(step), own) + at(Some(i + step), own);
            (f32::from(own) * (1.0 - 2.0 * BESIDE) + beside).round() as u8
        });
        mixed.collect()
    };
    pass(&pass(shown, 1), across)
}

/// The parts of four values in a row that give the place `t` between the middle two (Catmull-Rom).
fn curve(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [(2.0 * t2 - t - t3) / 2.0, (2.0 - 5.0 * t2 + 3.0 * t3) / 2.0, (t + 4.0 * t2 - 3.0 * t3) / 2.0, (t3 - t2) / 2.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty() -> RoadPicture {
        RoadPicture { tile: 4, shown: vec![0; 4 * TILES[0] * 4 * TILES[1]] }
    }

    #[test]
    fn a_pixel_shows_at_its_place_and_fades_to_the_next() {
        let mut picture = empty();
        // The second pixel of the second row, 250 m a side.
        picture.shown[4 * TILES[0] + 1] = 255;
        let [low, high] = RoadPicture::bounds();
        let middle = [low[0] + 375.0, high[1] - 375.0];
        assert_eq!(picture.road_at(middle), 1.0);
        assert_eq!(picture.road_at([middle[0] + 125.0, middle[1]]), 0.5625);
        assert_eq!(picture.road_at([middle[0], middle[1] - 250.0]), 0.0);
        assert_eq!(picture.road_at([0.0, 0.0]), 0.0, "Rockport is not on it");
    }

    #[test]
    fn stairs_are_softened_and_a_plain_part_stays() {
        let soft = soften(&[0, 0, 0, 0, 100, 0, 0, 0, 0], 3);
        assert_eq!(soft, [2, 11, 2, 11, 49, 11, 2, 11, 2]);
        assert_eq!(soften(&[255; 12], 4), [255; 12]);
    }

    #[test]
    #[ignore = "needs both games (set NFSMW_GAME_DIR and NFSC_GAME_DIR)"]
    fn the_drawing_lies_on_the_roads_of_the_city() {
        let Some(path) = std::env::var_os("NFSMW_GAME_DIR") else { return };
        let Some(carbon) = super::super::open_install(None).unwrap() else { return };
        let dir = GameDir::open(path).unwrap();
        let mut index = crate::world::WorldIndex::open(&dir, crate::world::DEFAULT_TRACK).unwrap();
        index.join(super::super::CarbonCity::load(&carbon).unwrap()).unwrap();
        let picture = RoadPicture::load(&carbon).unwrap();
        let net = index.road_network.unwrap();
        let nodes: Vec<_> = net
            .nodes
            .iter()
            .map(|n| super::super::place::to_map(n.position.to_array()))
            .filter(|p| p[0] < -3700.0)
            .collect();
        let on = nodes.iter().filter(|p| picture.road_at([p[0], p[1]]) > 0.5).count();
        println!("{on} of {} places of the network are on a drawn road", nodes.len());
        assert!(nodes.len() > 1000 && on * 10 > nodes.len() * 9);
    }
}

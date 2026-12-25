//! The game's tiles taken apart: how bright each pixel's road or ground is, and how blue its water. The tiles of one map
//! are read as one field that runs on across their edges.

use crate::ui::assets::Image;

/// A pixel whose channels differ by no more than this is grey: ground or road. The water is blue.
const GREY: u8 = 24;
/// A pixel darker than this is empty: a tile's unused part.
const EMPTY: u8 = 8;
/// A grey this much brighter than the ground is a road's.
const ROAD_STEP: usize = 24;
/// The blue over the red of a pixel where its water starts to show, and how much more makes it full.
const WATER: (f32, f32) = (12.0, 26.0);
/// The cells along a tile's side in which the darkest pixel is kept: 13 m each on the game's maps.
const CELLS: usize = 64;

/// One tile: `side` pixels along each side.
struct Plate {
    side: usize,
    /// The brightness of the grey pixels; other pixels have none.
    grey: Vec<u8>,
    /// How much of a pixel is water.
    water: Vec<u8>,
    /// The darkest pixel of each cell.
    darkest: Vec<u8>,
}

/// The tiles of one map, numbered along the rows from the top left.
pub struct Plates {
    side: i32,
    /// The pixels along a side of the finest tile.
    fine: i32,
    plates: Vec<Option<Plate>>,
}

fn brightness([r, g, b, _]: [u8; 4]) -> u8 {
    (0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b)).round() as u8
}

impl Plate {
    /// The tile in `image`; `None` when it is not a square picture.
    fn new(image: &Image) -> Option<Self> {
        let side = image.width as usize;
        let pixels = image.rgba.as_chunks::<4>().0;
        if side == 0 || image.height as usize != side || pixels.len() < side * side {
            return None;
        }
        let mut plate = Self {
            side,
            grey: Vec::with_capacity(side * side),
            water: Vec::with_capacity(side * side),
            darkest: vec![u8::MAX; CELLS * CELLS],
        };
        for (i, pixel) in pixels[..side * side].iter().enumerate() {
            let [r, g, b, _] = *pixel;
            let light = brightness(*pixel);
            let grey = r.max(g).max(b) - r.min(g).min(b) <= GREY;
            plate.grey.push(match grey {
                true => light,
                false => 0,
            });
            let blue = (f32::from(b) - f32::from(r) - WATER.0) / WATER.1;
            plate.water.push((blue.clamp(0.0, 1.0) * 255.0) as u8);
            let cell = &mut plate.darkest[(i / side * CELLS / side) * CELLS + i % side * CELLS / side];
            *cell = (*cell).min(light);
        }
        // A tile coarser than the cells leaves some untouched: they take the pixel they lie on.
        for (i, cell) in plate.darkest.iter_mut().enumerate().filter(|_| side < CELLS) {
            *cell = brightness(pixels[(i / CELLS * side / CELLS) * side + i % CELLS * side / CELLS]);
        }
        Some(plate)
    }
}

impl Plates {
    /// The tiles `images` of a map `side` tiles wide and high.
    pub fn new(images: Vec<Option<Image>>, side: i32) -> Self {
        let plates: Vec<_> = images.iter().map(|image| image.as_ref().and_then(Plate::new)).collect();
        let fine = plates.iter().flatten().map(|plate| plate.side as i32).max().unwrap_or(1);
        Self { side, fine, plates }
    }

    /// The pixels along a side of the finest tile.
    pub fn fine(&self) -> i32 {
        self.fine
    }

    /// Whether the tile at `(column, row)` has a picture.
    pub fn has(&self, (column, row): (i32, i32)) -> bool {
        self.plate(column, row).is_some()
    }

    /// The brightness of the map's roads. `None` for a map without any.
    pub fn levels(&self) -> Option<f32> {
        let mut counts = [0_u64; 256];
        for plate in self.plates.iter().flatten() {
            // A finer tile counts no more than a coarse one.
            let weight = (self.fine as u64 / plate.side as u64).pow(2);
            // A sea drawn almost black passes for grey, and a wide one would pass for the ground.
            let dry = plate.grey.iter().zip(&plate.water).filter(|(grey, water)| **grey > EMPTY && **water == 0);
            for (&grey, _) in dry {
                counts[usize::from(grey)] += weight;
            }
        }
        let ground = median(&counts, 0)?;
        median(&counts, ground + ROAD_STEP).map(|road| road as f32)
    }

    fn plate(&self, column: i32, row: i32) -> Option<&Plate> {
        if !(0..self.side).contains(&column) || !(0..self.side).contains(&row) {
            return None;
        }
        self.plates.get((row * self.side + column) as usize)?.as_ref()
    }

    /// The grey and the water at pixel `(x, y)` of the whole map, counted in the finest tile's pixels.
    fn pixel(&self, x: i32, y: i32) -> [f32; 2] {
        let Some(plate) = self.plate(x.div_euclid(self.fine), y.div_euclid(self.fine)) else { return [0.0; 2] };
        let along = |v: i32| v.rem_euclid(self.fine) as usize * plate.side / self.fine as usize;
        let at = along(y) * plate.side + along(x);
        [f32::from(plate.grey[at]), f32::from(plate.water[at]) / 255.0]
    }

    /// The grey and the water at `(x, y)`, in tiles from the map's top left, between the four nearest pixels.
    pub fn at(&self, x: f32, y: f32) -> [f32; 2] {
        let (x, y) = (x * self.fine as f32 - 0.5, y * self.fine as f32 - 0.5);
        let (left, top) = (x.floor(), y.floor());
        let (fx, fy) = (x - left, y - top);
        let near = |dx: i32, dy: i32| self.pixel(left as i32 + dx, top as i32 + dy);
        let (a, b, c, d) = (near(0, 0), near(1, 0), near(0, 1), near(1, 1));
        std::array::from_fn(|i| {
            let upper = a[i] + (b[i] - a[i]) * fx;
            let lower = c[i] + (d[i] - c[i]) * fx;
            upper + (lower - upper) * fy
        })
    }

    /// The darkest pixel within `reach` cells of each cell of the tile at `(column, row)`, along its rows, and the cells
    /// along a side.
    pub fn darkest(&self, (column, row): (i32, i32), reach: i32) -> (Vec<u8>, usize) {
        let cells = CELLS as i32;
        let at = |x: i32, y: i32| {
            let plate = self.plate(column + x.div_euclid(cells), row + y.div_euclid(cells))?;
            Some(plate.darkest[(y.rem_euclid(cells) * cells + x.rem_euclid(cells)) as usize])
        };
        let around = |x: i32, y: i32| {
            let rows = y - reach..=y + reach;
            let all = rows.flat_map(|y| (x - reach..=x + reach).map(move |x| (x, y)));
            all.filter_map(|(x, y)| at(x, y)).min().unwrap_or(u8::MAX)
        };
        ((0..cells * cells).map(|i| around(i % cells, i / cells)).collect(), CELLS)
    }
}

/// The middle value of the counts from `from` on.
fn median(counts: &[u64; 256], from: usize) -> Option<usize> {
    let counts = counts.get(from..)?;
    let half = counts.iter().sum::<u64>().div_ceil(2);
    if half == 0 {
        return None;
    }
    let mut seen = 0;
    let at = counts.iter().position(|count| {
        seen += count;
        seen >= half
    })?;
    Some(from + at)
}

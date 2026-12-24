//! Where the pictures of a joined world lie (`docs/specs/carbon-map.md`): Rockport's own minimap picture, the extra
//! picture drawn from the roads Rockport's leaves out, and the square of the world map that holds both. Pure numbers.

use blackbox_minimap::Calibration;

/// How far the extra picture reaches past the last road outside Rockport's picture, metres.
pub const MARGIN_M: f32 = 400.0;
/// The most tiles the extra picture has along a side.
pub const MAX_SIDE: i32 = 16;
/// The hills with the exit and the canyon road: west, south, east and north, metres. The north side falls towards the west
/// along Rockport's coast road, by so much a metre.
const BETWEEN: [f32; 4] = [-1300.0, 900.0, -590.0, 2640.0];
const COAST_SLOPE: f32 = 0.38;

/// A square picture cut into `side` x `side` tiles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Square {
    pub calibration: Calibration,
    pub side: i32,
}

/// Whether `p` lies on the picture `calibration` places (its edges included).
pub fn covers(calibration: &Calibration, p: [f32; 2]) -> bool {
    let [u, v] = calibration.to_map(p);
    (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v)
}

/// Whether `p` lies in the hills between Rockport's highway and the sea, where the exit and the canyon road run. They are
/// on Rockport's picture, which has nothing there: its own coast road stays north of them.
fn between(p: [f32; 2]) -> bool {
    let [west, south, east, north] = BETWEEN;
    p[0] > west && p[0] < east && p[1] > south && p[1] < north + (p[0] - east) * COAST_SLOPE
}

/// Whether Rockport's picture has what there is to show at `p`.
pub fn rockport_shows(rockport: &Calibration, p: [f32; 2]) -> bool {
    covers(rockport, p) && !between(p)
}

/// The world point at picture units `map` of `calibration`: the inverse of `Calibration::to_map`.
pub fn to_world(calibration: &Calibration, map: [f32; 2]) -> [f32; 2] {
    [calibration.origin[0] + map[0] * calibration.width, calibration.origin[1] + (1.0 - map[1]) * calibration.width]
}

/// The least box (low, high corners) round the points that Rockport's picture does not show, `None` when it shows them all.
pub fn outside_box<'a>(
    rockport: &Calibration,
    points: impl IntoIterator<Item = &'a [f32; 2]>,
) -> Option<[[f32; 2]; 2]> {
    let mut low = [f32::INFINITY; 2];
    let mut high = [f32::NEG_INFINITY; 2];
    for p in points.into_iter().filter(|p| !rockport_shows(rockport, **p)) {
        low = [low[0].min(p[0]), low[1].min(p[1])];
        high = [high[0].max(p[0]), high[1].max(p[1])];
    }
    (low[0] <= high[0]).then_some([low, high])
}

/// The extra picture over `bounds` (and [`MARGIN_M`] round it): tiles as wide in metres as Rockport's, so the minimap
/// keeps its scale, as many as cover the box, centred on it. `None` for a box too large for [`MAX_SIDE`] tiles.
pub fn extra_square(rockport: &Calibration, rockport_side: i32, bounds: [[f32; 2]; 2]) -> Option<Square> {
    let tile = rockport.width / rockport_side as f32;
    let [low, high] = bounds;
    let extent = (high[0] - low[0]).max(high[1] - low[1]) + 2.0 * MARGIN_M;
    let side = (extent / tile).ceil().max(1.0) as i32;
    if side > MAX_SIDE {
        return None;
    }
    let width = side as f32 * tile;
    let centre = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
    let calibration = Calibration { origin: [centre[0] - width / 2.0, centre[1] - width / 2.0], width };
    Some(Square { calibration, side })
}

/// The square of the world map: the least one that holds both pictures, centred on them.
pub fn world_square(rockport: &Calibration, extra: &Calibration) -> Calibration {
    let low = [rockport.origin[0].min(extra.origin[0]), rockport.origin[1].min(extra.origin[1])];
    let high = [
        (rockport.origin[0] + rockport.width).max(extra.origin[0] + extra.width),
        (rockport.origin[1] + rockport.width).max(extra.origin[1] + extra.width),
    ];
    let width = (high[0] - low[0]).max(high[1] - low[1]);
    let centre = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
    Calibration { origin: [centre[0] - width / 2.0, centre[1] - width / 2.0], width }
}

/// Which picture the minimap shows for a car at `p`: Rockport's wherever it shows the roads there, else the extra one
/// where that covers the car, else Rockport's again (the car is off both, and Rockport's is the one the game had).
pub fn extra_shows(rockport: &Calibration, extra: &Calibration, p: [f32; 2]) -> bool {
    !rockport_shows(rockport, p) && covers(extra, p)
}

/// The centre of a picture, world metres.
pub fn centre(calibration: &Calibration) -> [f32; 2] {
    let half = calibration.width / 2.0;
    [calibration.origin[0] + half, calibration.origin[1] + half]
}

/// The world map's first view: the zoom at which a view of `world` is as wide as Rockport's picture (so Rockport opens as
/// it always did), and `at` in picture units of `world` for its centre.
pub fn home_view(world: &Calibration, rockport: &Calibration, at: [f32; 2]) -> (f32, [f32; 2]) {
    (world.width / rockport.width, world.to_map(at))
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;

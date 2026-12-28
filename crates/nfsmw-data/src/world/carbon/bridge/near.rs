//! Which stations of a road can be the nearest to a place. The ground is asked for millions of places, and going through
//! every station for each took most of the time of the load into the city.

use super::line::Station;

/// The side of a cell, metres.
const CELL: f32 = 4.0;
/// More than the rounding of a distance, metres.
const SLACK: f32 = 0.05;

/// The stations of a stretch by cell of the ground.
pub struct Nearest {
    low: [f32; 2],
    columns: usize,
    /// Where the stations of each cell begin in `stations`, and the end of the last cell.
    starts: Vec<u32>,
    stations: Vec<u16>,
}

impl Nearest {
    /// For places between the corners `low` and `high`. No station further than `reach` from a place is asked for there.
    pub fn new(stations: &[Station], [low, high]: [[f32; 2]; 2], reach: f32) -> Self {
        let [columns, rows] = [0, 1].map(|i| ((high[i] - low[i]) / CELL) as usize + 1);
        let mut cells = vec![Vec::new(); columns * rows];
        for (index, station) in stations.iter().enumerate() {
            let cell = |i: usize, by: f32| ((station.position[i] + by - low[i]) / CELL).max(0.0) as usize;
            let around = reach + SLACK;
            for row in cell(1, -around)..=cell(1, around).min(rows - 1) {
                for column in cell(0, -around)..=cell(0, around).min(columns - 1) {
                    cells[row * columns + column].push(index as u16);
                }
            }
        }
        let mut starts = vec![0];
        let mut kept = Vec::new();
        for (at, cell) in cells.iter().enumerate() {
            let corner = [(at % columns) as f32, (at / columns) as f32];
            let corner = [0, 1].map(|i| low[i] + corner[i] * CELL);
            // One that is further from all of the cell than another one is at most is the nearest nowhere in it.
            let spans = cell.iter().map(|&index| (index, span(&stations[usize::from(index)], corner)));
            let bound = spans.clone().map(|(_, [_, most])| most).fold(f32::INFINITY, f32::min) + SLACK;
            kept.extend(spans.filter(|(_, [least, _])| *least <= bound).map(|(index, _)| index));
            starts.push(kept.len() as u32);
        }
        Self { low, columns, starts, stations: kept }
    }

    /// The stations that can be the nearest to `p`, in the order of the road; none when all are out of reach. `p` lies
    /// between the corners.
    pub fn to(&self, p: [f32; 2]) -> impl Iterator<Item = usize> + '_ {
        let [column, row] = [0, 1].map(|i| ((p[i] - self.low[i]) / CELL) as usize);
        let cell = row * self.columns + column;
        let range = self.starts[cell] as usize..self.starts[cell + 1] as usize;
        self.stations[range].iter().map(|&index| usize::from(index))
    }
}

/// The least and the most distance between a station and the places of the cell at `corner`.
fn span(station: &Station, corner: [f32; 2]) -> [f32; 2] {
    let from = [0, 1].map(|i| station.position[i] - corner[i]);
    let least = from.map(|by| by - by.clamp(0.0, CELL));
    let most = from.map(|by| by.abs().max((by - CELL).abs()));
    [least, most].map(|[x, y]| x.hypot(y))
}

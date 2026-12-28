//! The line a road follows: straight and bent pieces, each going on where the last one ends, and a height for each place on
//! them. Map space (x, y, height), metres; headings anticlockwise from +x.

/// A place on the line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Station {
    /// Metres from the start.
    pub along: f32,
    pub position: [f32; 3],
    pub heading: f32,
    /// How far it rises for each metre to the right.
    pub bank: f32,
}

impl Station {
    /// The place `right` metres to the right on the cross slope there, and `up` metres above it.
    pub fn beside(&self, right: f32, up: f32) -> [f32; 3] {
        let (sin, cos) = self.heading.sin_cos();
        let [x, y, z] = self.position;
        [x + sin * right, y - cos * right, z + self.bank * right + up]
    }
}

/// A piece of the line: how long it is, and how far it turns left over that length, radians.
#[derive(Debug, Clone, Copy)]
pub struct Piece {
    pub length: f32,
    pub turn: f32,
}

/// The height of a place on the line, and the slope there.
#[derive(Debug, Clone, Copy)]
pub struct Height {
    pub along: f32,
    pub height: f32,
    pub slope: f32,
}

#[derive(Debug, Clone)]
pub struct Line {
    /// Where each piece begins, and how it goes on.
    pieces: Vec<(Start, Piece)>,
    heights: Vec<Height>,
    /// Places along the line and the cross slope there.
    banks: Vec<[f32; 2]>,
    pub length: f32,
}

#[derive(Debug, Clone, Copy)]
struct Start {
    along: f32,
    at: [f32; 2],
    heading: f32,
}

impl Start {
    fn after(self, piece: Piece, by: f32) -> Self {
        let turned = self.heading + piece.turn * by / piece.length;
        let along = self.along + by;
        if piece.turn == 0.0 {
            let (sin, cos) = self.heading.sin_cos();
            return Self { along, at: [self.at[0] + cos * by, self.at[1] + sin * by], ..self };
        }
        let radius = piece.length / piece.turn;
        let (from, to) = (self.heading.sin_cos(), turned.sin_cos());
        let at = [self.at[0] + (to.0 - from.0) * radius, self.at[1] - (to.1 - from.1) * radius];
        Self { along, at, heading: turned }
    }
}

impl Line {
    /// The line from `at` on, which leaves it in the direction of `heading`. There are pieces and heights, the heights in order.
    pub fn new(at: [f32; 2], heading: f32, pieces: &[Piece], heights: Vec<Height>) -> Self {
        let mut start = Start { along: 0.0, at, heading };
        let mut placed = Vec::with_capacity(pieces.len());
        for &piece in pieces {
            placed.push((start, piece));
            start = start.after(piece, piece.length);
        }
        Self { pieces: placed, heights, banks: Vec::new(), length: start.along }
    }

    /// The same line with cross slopes: what each of `banks`, in order, gives a place along it, and evenly between them.
    pub fn banked(self, banks: Vec<[f32; 2]>) -> Self {
        Self { banks, ..self }
    }

    /// The place `along` metres from the start. Before the start and past the end the line goes straight on.
    pub fn at(&self, along: f32) -> Station {
        let inside = along.clamp(0.0, self.length);
        let index = self.pieces.partition_point(|(start, _)| start.along <= inside).max(1) - 1;
        let (start, piece) = self.pieces[index];
        let place = start.after(piece, inside - start.along);
        let straight = Piece { length: 1.0, turn: 0.0 };
        let [x, y] = place.after(straight, along - inside).at;
        Station { along, position: [x, y, self.height(along)], heading: place.heading, bank: self.bank(along) }
    }

    /// A cubic between two of the heights.
    fn height(&self, along: f32) -> f32 {
        let next = self.heights.partition_point(|h| h.along <= along);
        let straight = |h: &Height| h.height + h.slope * (along - h.along);
        let (Some(a), Some(b)) = (next.checked_sub(1).and_then(|i| self.heights.get(i)), self.heights.get(next)) else {
            return self.heights.get(next.min(self.heights.len() - 1)).map_or(0.0, straight);
        };
        let whole = b.along - a.along;
        let t = (along - a.along) / whole;
        let (t2, t3) = (t * t, t * t * t);
        (2.0 * t3 - 3.0 * t2 + 1.0) * a.height
            + (t3 - 2.0 * t2 + t) * whole * a.slope
            + (3.0 * t2 - 2.0 * t3) * b.height
            + (t3 - t2) * whole * b.slope
    }

    fn bank(&self, along: f32) -> f32 {
        between(&self.banks, along).unwrap_or(0.0)
    }
}

/// What a table of places along a line and values, in order, gives `along`: evenly between two of them, and the nearest
/// before the first and past the last. None when it is empty.
pub fn between(table: &[[f32; 2]], along: f32) -> Option<f32> {
    let next = table.partition_point(|b| b[0] <= along);
    let before = next.checked_sub(1).and_then(|i| table.get(i));
    match (before, table.get(next)) {
        (Some(a), Some(b)) => Some(a[1] + (b[1] - a[1]) * (along - a[0]) / (b[0] - a[0])),
        (Some(only), None) | (None, Some(only)) => Some(only[1]),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    fn bent() -> Line {
        let pieces = [
            Piece { length: 100.0, turn: 0.0 },
            Piece { length: 50.0 * FRAC_PI_2, turn: FRAC_PI_2 },
            Piece { length: 80.0, turn: -0.4 },
        ];
        let height = |along, height, slope| Height { along, height, slope };
        Line::new([10.0, 20.0], 0.0, &pieces, vec![height(0.0, 5.0, 0.1), height(120.0, 20.0, 0.0)])
    }

    #[test]
    fn the_line_has_no_breaks() {
        let line = bent();
        let mut last = line.at(-2.0);
        for step in -19..(line.length as i32 * 10 + 20) {
            let next = line.at(step as f32 / 10.0);
            let gap: f32 = (0..3).map(|i| (next.position[i] - last.position[i]).powi(2)).sum::<f32>().sqrt();
            assert!((0.05..0.15).contains(&gap), "{last:?} {next:?}");
            assert!((next.heading - last.heading).abs() < 0.01, "{last:?} {next:?}");
            last = next;
        }
    }

    #[test]
    fn a_quarter_turn_left_goes_on_at_a_right_angle() {
        let station = bent().at(100.0 + 50.0 * FRAC_PI_2);
        assert!((station.position[0] - 160.0).abs() < 0.01 && (station.position[1] - 70.0).abs() < 0.01, "{station:?}");
        assert!((station.heading - FRAC_PI_2).abs() < 1e-3);
        assert_eq!(station.position[2], 20.0);
    }

    #[test]
    fn the_cross_slope_changes_evenly_between_its_places() {
        let line = bent().banked(vec![[10.0, 0.1], [20.0, -0.1]]);
        assert_eq!([0.0, 15.0, 50.0].map(|along| line.at(along).bank), [0.1, 0.0, -0.1]);
        let level = line.at(0.0).position[2];
        assert!((line.at(0.0).beside(5.0, 1.0)[2] - level - 1.5).abs() < 1e-4);
    }
}

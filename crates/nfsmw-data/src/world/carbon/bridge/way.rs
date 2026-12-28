//! Where the roads made here run through what is there: the space each of them needs.

use std::ops::Range;
use std::sync::LazyLock;

use super::line::Station;
use super::near::Nearest;
use super::road::Road;
use super::{bridge, exit, tunnel};

/// The metres beside the deck that are cleared too in the open, beside a road that is there, and in a tunnel.
const MARGIN: f32 = 2.5;
const CLOSE: f32 = 0.5;
const BORED: f32 = 0.4;
/// The metres beside a deck that lies on a road where the ground is kept below it: the longest side the ground is cut to, so
/// that no triangle reaches over the deck from beyond. From there it may rise by this much a metre, as far as the margin
/// goes: on the shore a cliff stands beside the deck, in Palmont a lawn.
const LEVEL: f32 = 2.5;
const RISE: f32 = 0.6;
const CLIFF: f32 = 3.0;
const LAWN: f32 = 8.0;
/// The depth under the deck the ground is pressed to.
pub const UNDER: f32 = 1.0;
/// Nothing this high above an open road is in the way.
const HEADROOM: f32 = 45.0;
/// The same where the bridge begins: a cliff stands along the right edge of the canyon road there, and from 7 m up it hangs
/// over that edge. Its foot reaches so far in over it, metres.
const OVERHANG: f32 = 6.0;
const FOOT: f32 = 0.7;
/// The depth ground is pressed to under a deck that lies on a road.
const JUST_UNDER: f32 = 0.12;
/// The same beside that deck, and under its first and last metres, where the road goes under it and comes out again.
const FLUSH: f32 = 0.02;
const COMES_OUT: f32 = 6.0;
/// How near to an end of a parapet something may stand in its line: there the road's own barrier goes on.
const JOINED: f32 = 2.0;
/// How far in from the edge of a deck without a parapet something may stand: the barriers of the road it lies on do.
const ON_EDGE: f32 = 0.3;
/// The first and the last metres of the bridge that are over land.
const LAUNCH: f32 = 260.0;
const LANDING: f32 = 130.0;
/// Where along the bridge the canyon road turns away under its deck and where that road has left it, and how long the deck
/// lies on Palmont's road at the end.
const TURNS: f32 = 38.0;
const LEFT: f32 = 140.0;
const ON_ROAD: f32 = 75.0;
/// How long the exit runs beside the road it leaves, and how long it lies on the canyon road at its end.
const LEAVING: f32 = 30.0;
const MEETING: f32 = 51.0;
/// The metres between the places a stretch is known by.
const STEP: f32 = 1.0;

/// How a road meets the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// In the open: nothing stays above the deck.
    Open,
    /// The same, but the deck slides under a road that is there, and that road stays as it is.
    Beside,
    /// The deck lies on a road that is there and covers it: whatever would come up through the deck is pressed to just below.
    Laid,
    /// Through the ground: what lies above the tunnel stays.
    Bored,
}

/// The part of a road that runs through what is there.
struct Stretch {
    road: &'static Road,
    stations: Vec<Station>,
    nearest: Nearest,
    kind: Kind,
    margin: f32,
    /// Low and high corner.
    bounds: [[f32; 2]; 2],
}

/// What a road needs at a place.
#[derive(Debug, Clone, Copy)]
pub struct Way {
    /// The height of the deck.
    pub deck: f32,
    /// Everything under this height is in the way.
    pub top: f32,
    pub kind: Kind,
    /// Whether the place is on the deck, not on the margin beside it.
    pub on_deck: bool,
    /// How far beside the deck the place is, metres.
    beside: f32,
    /// The depth the ground is pressed to under this part of the deck.
    under: f32,
    /// How far beside the deck what stands there is in the way: the parapet needs its room, and without one the
    /// edge of the deck is left to the barriers of the road below.
    room: f32,
}

impl Way {
    /// The height the ground is pressed to.
    pub fn floor(&self) -> f32 {
        if self.kind == Kind::Laid && !self.on_deck {
            return self.deck - FLUSH + (self.beside - LEVEL).max(0.0) * RISE;
        }
        self.deck - self.under
    }

    /// Whether what stands there is in the way too, not only the ground.
    pub fn is_clear(&self) -> bool {
        self.kind != Kind::Laid || self.beside < self.room
    }
}

static STRETCHES: LazyLock<Vec<Stretch>> = LazyLock::new(|| {
    let (exit, bridge) = (exit(), bridge());
    let mut all = Vec::new();
    let mut add = |road: &'static Road, range: Range<f32>, kind: Kind, margin: f32| {
        let count = ((range.end - range.start) / STEP).ceil() as usize;
        let stations: Vec<_> = (0..=count)
            .map(|i| road.line.at(range.start + (range.end - range.start) * i as f32 / count as f32))
            .collect();
        let reach = road.half_widths()[1] + margin;
        let corner = |start: f32, pick: fn(f32, f32) -> f32| {
            [0, 1].map(|i| stations.iter().map(|s| s.position[i]).fold(start, pick))
        };
        let (low, high) = (corner(f32::INFINITY, f32::min), corner(f32::NEG_INFINITY, f32::max));
        let bounds = [low.map(|v| v - reach), high.map(|v| v + reach)];
        let nearest = Nearest::new(&stations, bounds, reach + STEP);
        all.push(Stretch { road, stations, nearest, kind, margin, bounds });
    };
    let (tunnel, end) = (&exit.tunnel, exit.line.length);
    add(exit, 0.0..LEAVING, Kind::Beside, 0.0);
    add(exit, LEAVING..tunnel.start, Kind::Beside, MARGIN);
    add(exit, tunnel.clone(), Kind::Bored, BORED);
    add(exit, tunnel.end..end - MEETING, Kind::Beside, MARGIN);
    add(exit, end - MEETING..end, Kind::Laid, CLOSE);
    add(bridge, 0.0..TURNS, Kind::Laid, CLOSE);
    add(bridge, TURNS..LEFT, Kind::Laid, CLIFF);
    add(bridge, LEFT..LAUNCH, Kind::Open, MARGIN);
    let end = bridge.line.length;
    add(bridge, end - LANDING..end - ON_ROAD, Kind::Open, MARGIN);
    add(bridge, end - ON_ROAD..end, Kind::Laid, LAWN);
    all
});

/// What the roads made here need at `p`, if one of them passes there.
pub fn at(p: [f32; 2]) -> Option<Way> {
    STRETCHES.iter().find_map(|stretch| stretch.at(p))
}

/// Whether any of them may pass through a box.
pub fn near(low: [f32; 2], high: [f32; 2]) -> bool {
    STRETCHES.iter().any(|s| (0..2).all(|i| high[i] >= s.bounds[0][i] && low[i] <= s.bounds[1][i]))
}

impl Stretch {
    fn at(&self, p: [f32; 2]) -> Option<Way> {
        if (0..2).any(|i| p[i] < self.bounds[0][i] || p[i] > self.bounds[1][i]) {
            return None;
        }
        let distance = |s: &Station| (s.position[0] - p[0]).powi(2) + (s.position[1] - p[1]).powi(2);
        let stations = self.nearest.to(p).map(|index| &self.stations[index]);
        let nearest = stations.min_by(|a, b| distance(a).total_cmp(&distance(b)))?;
        let (sin, cos) = nearest.heading.sin_cos();
        let by = [p[0] - nearest.position[0], p[1] - nearest.position[1]];
        let (right, onward) = (by[0] * sin - by[1] * cos, by[0] * cos + by[1] * sin);
        let half = self.road.half_width(nearest.along);
        if right.abs() >= half + self.margin || onward.abs() > STEP {
            return None;
        }
        let deck = nearest.position[2] + nearest.bank * right;
        let top = deck + self.height(nearest.along, right - half);
        let on_deck = right.abs() < half - 0.3;
        let within = COMES_OUT..self.road.line.length - COMES_OUT;
        let under = match self.kind {
            Kind::Laid if !within.contains(&nearest.along) => FLUSH,
            Kind::Laid => JUST_UNDER,
            _ => UNDER,
        };
        let side = usize::from(right > 0.0);
        let walled = [-JOINED, JOINED].iter().all(|by| self.road.is_walled(side, nearest.along + by));
        let room = if walled { CLOSE } else { -ON_EDGE };
        Some(Way { deck, top, kind: self.kind, on_deck, beside: right.abs() - half, under, room })
    }

    /// How high above the deck something has to be to be out of the way, so far to the right of its right edge.
    fn height(&self, along: f32, outside: f32) -> f32 {
        if self.kind == Kind::Bored {
            return tunnel::CEILING;
        }
        // The cliff itself stays as it is.
        let by_the_cliff = self.kind == Kind::Laid && std::ptr::eq(self.road, bridge()) && along < TURNS;
        match (by_the_cliff, outside > -FOOT) {
            (false, _) => HEADROOM,
            (true, false) => OVERHANG,
            (true, true) => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_is_as_wide_as_the_road_and_as_high_as_its_tunnel() {
        let road = exit();
        let station = road.line.at((road.tunnel.start + road.tunnel.end) / 2.0);
        let half = road.half_width(station.along);
        let place = |right: f32| {
            let [x, y, _] = station.beside(right, 0.0);
            at([x, y])
        };
        let way = place(0.0).unwrap();
        assert!(way.kind == Kind::Bored && way.on_deck && (way.deck - station.position[2]).abs() < 0.1);
        assert!(!place(half + 0.2).unwrap().on_deck);
        assert!(place(half + 4.0).is_none() && place(-half - 4.0).is_none());
    }

    #[test]
    fn the_nearest_station_is_the_one_of_all_of_them() {
        for stretch in STRETCHES.iter() {
            let ([low, high], reach) = (stretch.bounds, stretch.road.half_widths()[1] + stretch.margin + STEP);
            let across = |i: usize, step: usize| low[i] + (high[i] - low[i]) * step as f32 / 300.0;
            for p in (0..=300 * 301).map(|n| [across(0, n % 301), across(1, n / 301)]) {
                let distance = |i: &usize| {
                    let at = stretch.stations[*i].position;
                    (at[0] - p[0]).powi(2) + (at[1] - p[1]).powi(2)
                };
                let nearest = |a: &usize, b: &usize| distance(a).total_cmp(&distance(b));
                let of_all = (0..stretch.stations.len()).min_by(nearest).filter(|i| distance(i) < reach * reach);
                let found = stretch.nearest.to(p).min_by(nearest).filter(|i| distance(i) < reach * reach);
                assert_eq!(found, of_all, "{p:?}");
            }
        }
    }

    #[test]
    fn the_barriers_of_the_road_below_stay_until_the_parapet_begins() {
        let road = bridge();
        let is_clear = |along: f32, from_edge: f32| {
            let [x, y, _] = road.line.at(along).beside(from_edge - road.half_width(along), 0.0);
            at([x, y]).unwrap().is_clear()
        };
        assert!(!is_clear(1.0, 0.2) && is_clear(1.0, 0.6));
        assert!(is_clear(road.walls[0].range.start + 3.0, 0.0));
    }

    #[test]
    fn the_cliff_where_the_bridge_begins_stays() {
        let (station, half) = (bridge().line.at(20.0), bridge().half_width(20.0));
        let height = |right: f32| {
            let [x, y, _] = station.beside(right, 0.0);
            let way = at([x, y]).unwrap();
            way.top - way.deck
        };
        assert_eq!([half + 0.2, half - 1.0, -half - 0.2].map(|right| height(right).round()), [0.0, 6.0, 6.0]);
    }

    #[test]
    fn the_bridge_over_the_sea_is_in_nothings_way() {
        let [x, y, _] = bridge().line.at(900.0).position;
        assert!(at([x, y]).is_none());
    }
}

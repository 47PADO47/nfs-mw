//! The lines of the roads made here, and what each has along it. The heights and the cross slopes at their ends were measured
//! on the roads they meet: Rockport's west highway, the canyon's own road at both places and Palmont's street.

use std::ops::Range;
use std::sync::LazyLock;

use super::line::{Height, Line, Piece};
use super::road::{Road, Wall};
use super::surface::{CANYON, HIGHWAY, PALMONT, SLIP_ROAD, VIADUCT};

/// How far the deck lies under a road it slides under, so that the road is the one seen and driven on, how far above one
/// that it covers, and how far above it where it begins on one.
const SINK: f32 = 0.06;
const LIFT: f32 = 0.03;
const EDGE: f32 = 0.01;

const fn straight(length: f32) -> Piece {
    Piece { length, turn: 0.0 }
}

fn bend(radius: f32, degrees: f32) -> Piece {
    let turn = degrees.to_radians();
    Piece { length: radius * turn.abs(), turn }
}

fn over(length: f32, degrees: f32) -> Piece {
    Piece { length, turn: degrees.to_radians() }
}

/// The heights of the roads that are there, and how far the deck lies above them.
fn heights(all: &[[f32; 3]], lift: f32) -> impl Iterator<Item = Height> {
    all.iter().map(move |&[along, height, slope]| Height { along, height: height + lift, slope })
}

fn wall(range: Range<f32>, sloped: [bool; 2]) -> Wall {
    Wall { range, sloped }
}

/// The walls of the cutting in front of the tunnel stand half a metre higher than the hill behind them.
const CUTTING: [[[f32; 2]; 7]; 2] = [
    [[99.0, 240.9], [104.0, 242.3], [112.0, 246.4], [118.0, 247.5], [130.0, 248.8], [142.0, 249.6], [150.0, 250.4]],
    [[74.0, 239.0], [82.0, 241.3], [94.0, 242.8], [106.0, 244.6], [124.0, 248.0], [142.0, 251.3], [150.0, 252.4]],
];

/// From the southbound side of Rockport's west highway through the mountain south of it to the foot of the canyon road. It
/// leaves the highway under its last lane and the shoulder, and ends on the canyon road, in line with it, at the first of the
/// barriers along that road's edge.
static EXIT: LazyLock<Road> = LazyLock::new(|| {
    let [from, on, down, end] = [40.0, 100.0, 215.0, 19.0].map(straight);
    let turns = [over(160.0, 25.0), over(160.0, -26.0), over(50.0, 1.03), over(50.0, -1.03)];
    let pieces = [from, bend(250.0, -18.0), on, turns[0], turns[1], down, turns[2], turns[3], end];
    let line = Line::new(
        [-577.05, 2679.15],
        263f32.to_radians(),
        &pieces,
        heights(
            &[
                [0.0, 230.44, 0.1],
                [24.0, 232.92, 0.105],
                [60.0, 236.66, 0.103],
                [84.0, 239.1, 0.09],
                [125.0, 240.6, -0.02],
                [155.0, 238.0, -0.14],
                [250.0, 224.7, -0.13],
                [285.0, 222.0, 0.0],
                [330.0, 225.2, 0.12],
                [500.0, 247.5, 0.11],
                [560.0, 253.0, 0.06],
                [760.0, 263.6, 0.035],
                [806.0, 264.6, -0.02],
            ],
            -SINK,
        )
        .chain(heights(
            &[
                [827.5, 263.48, -0.098],
                [839.5, 262.41, -0.077],
                [851.5, 261.59, -0.06],
                [863.5, 260.94, -0.048],
                [872.5, 260.53, -0.044],
            ],
            LIFT,
        ))
        .collect(),
    );
    let banks = vec![
        [0.0, 0.067],
        [42.0, 0.067],
        [84.0, 0.043],
        [115.0, 0.0],
        [780.0, 0.0],
        [827.5, -0.144],
        [843.5, -0.162],
        [859.5, -0.17],
        [872.5, -0.176],
    ];
    let line = line.banked(banks);
    let end = line.length;
    Road {
        name: "EXIT",
        line,
        halves: vec![[0.0, 7.0]],
        surfaces: vec![(0.0, &SLIP_ROAD), (90.0, &HIGHWAY), (150.0, &PALMONT), (538.0, &VIADUCT), (790.0, &CANYON)],
        light: vec![
            [838.0, 1.0],
            [844.0, 0.92],
            [850.0, 1.06],
            [856.0, 1.04],
            [862.0, 0.84],
            [868.0, 0.47],
            [872.5, 0.38],
        ],
        walls: [wall(88.0..end, [true, false]), wall(74.0..866.0, [true, false])],
        rail: 29.0..74.0,
        rock: 0.0..0.0,
        raised: 538.0..790.0,
        tunnel: 150.0..538.0,
        cutting: [&CUTTING[0], &CUTTING[1]],
    }
});

/// From the end of the canyon road on the shore over the sea to the corner of Palmont that lies nearest. It lies on the canyon
/// road and covers it where that road turns away, and it ends in the middle of the straight part of Palmont's street, whose
/// bend comes in from the left before that.
static BRIDGE: LazyLock<Road> = LazyLock::new(|| {
    // The two bends are alike and opposite: it ends in the direction it starts in, 149 m further north.
    let turn = 5.397_938;
    let pieces = [straight(150.0), bend(700.0, -turn), straight(1512.998), bend(700.0, turn), straight(70.0)];
    let end: f32 = pieces.iter().map(|piece| piece.length).sum();
    let first = heights(&[[0.0, 7.98, 0.013]], EDGE);
    let over = [
        [8.0, 8.116, 0.026],
        [16.0, 8.386, 0.037],
        [24.0, 8.705, 0.042],
        [32.0, 9.056, 0.041],
        [40.0, 9.33, 0.042],
        [48.0, 9.714, 0.049],
        [60.0, 10.31, 0.0485],
        [80.0, 11.26, 0.0475],
        [100.0, 12.17, 0.045],
        [120.0, 13.05, 0.041],
        [135.0, 13.66, 0.04],
        [220.0, 18.2, 0.055],
        [1400.0, 83.0, 0.05],
        [1600.0, 88.5, 0.0],
        [end - 62.0, 83.07, -0.062],
        [end - 52.0, 82.41, -0.064],
        [end - 42.0, 81.79, -0.058],
        [end - 32.0, 81.23, -0.052],
        [end - 22.0, 80.74, -0.045],
        [end - 12.0, 80.33, -0.037],
        [end, 79.93, -0.026],
    ];
    let line =
        Line::new([-1804.01, 1238.3], std::f32::consts::PI, &pieces, first.chain(heights(&over, LIFT)).collect());
    let banks = vec![
        [20.0, 0.0],
        [60.0, 0.005],
        [100.0, 0.01],
        [130.0, 0.012],
        [170.0, 0.0],
        [end - 70.0, 0.0],
        [end - 32.0, 0.004],
        [end, 0.0],
    ];
    // The wall of the left side goes on in line with the first of the barriers of the canyon road there. The next of them would
    // break and let a car into the sea.
    Road {
        name: "BRIDGE",
        line: line.banked(banks),
        halves: vec![[0.0, 7.2], [30.0, 7.2], [60.0, 8.6], [75.0, 10.0], [end - 34.0, 10.0], [end - 4.0, 8.0]],
        surfaces: vec![(0.0, &CANYON), (170.0, &PALMONT)],
        light: vec![[0.0, 0.39], [8.0, 0.32], [32.0, 0.34], [64.0, 0.34], [80.0, 0.37], [110.0, 0.38], [150.0, 1.0]],
        walls: [wall(3.2..end - 70.0, [false, true]), wall(56.0..end - 26.0, [true, true])],
        rail: 0.0..0.0,
        rock: 2.0..22.0,
        raised: 170.0..end - 75.0,
        tunnel: 0.0..0.0,
        cutting: [&[], &[]],
    }
});

pub fn exit() -> &'static Road {
    &EXIT
}

pub fn bridge() -> &'static Road {
    &BRIDGE
}

pub fn roads() -> [&'static Road; 2] {
    [exit(), bridge()]
}

/// Walls across the parts of the canyon road that lead nowhere here, from one end to the other: the road uphill of the exit.
pub const CLOSED: [[[f32; 3]; 2]; 1] = [[[-846.3, 1913.0, 262.7], [-863.0, 1912.0, 260.5]]];

/// Walls nobody sees, where a car would drive into a cliff of the canyon road and drop out of the world: the last metres before
/// the bridge, up to where its own wall in the rock begins.
pub const ROCK: [[[f32; 3]; 2]; 1] = [[[-1796.5, 1245.1, 8.0], [-1806.5, 1245.5, 8.0]]];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_road_ends_where_it_meets_the_next() {
        let end = exit().line.at(exit().line.length);
        assert!((end.position[0] + 861.35).abs() < 0.1 && (end.position[1] - 1863.51).abs() < 0.1, "{end:?}");
        let end = bridge().line.at(bridge().line.length);
        assert!((end.position[0] + 3662.0).abs() < 0.1 && (end.position[1] - 1386.84).abs() < 0.1, "{end:?}");
        assert!((end.heading - std::f32::consts::PI).abs() < 1e-4 && (end.position[2] - 79.96).abs() < 0.01);
    }

    #[test]
    fn no_road_is_steep() {
        for road in roads() {
            for along in 1..road.line.length as i32 {
                let slope = road.line.at(along as f32).position[2] - road.line.at(along as f32 - 1.0).position[2];
                assert!(slope.abs() < 0.17, "{} {along}: {slope}", road.name);
            }
        }
    }
}

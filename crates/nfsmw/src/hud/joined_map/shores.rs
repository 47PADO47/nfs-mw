//! The coast of the land round Rockport's picture: Palmont's, traced from the ground of its city, and the shore west of
//! Rockport, which neither game has and which is drawn here so that the picture's land ends in the sea.

/// The land of Palmont and its bay, which is cut out of it.
const PALMONT: [[f32; 2]; 80] = [
    [-6320.0, -1880.0],
    [-6160.0, -1780.0],
    [-5840.0, -1760.0],
    [-5660.0, -1560.0],
    [-4960.0, -1320.0],
    [-3480.0, -1120.0],
    [-3180.0, -540.0],
    [-3020.0, 120.0],
    [-3000.0, 780.0],
    [-3120.0, 1400.0],
    [-3700.0, 1640.0],
    [-3620.0, 1740.0],
    [-3240.0, 1780.0],
    [-3680.0, 2920.0],
    [-4000.0, 3220.0],
    [-4120.0, 3580.0],
    [-4280.0, 3560.0],
    [-4400.0, 3420.0],
    [-4660.0, 3400.0],
    [-4820.0, 3560.0],
    [-5120.0, 3540.0],
    [-5220.0, 3640.0],
    [-5200.0, 3880.0],
    [-5280.0, 4040.0],
    [-5560.0, 3900.0],
    [-5800.0, 3940.0],
    [-6280.0, 3480.0],
    [-6440.0, 3760.0],
    [-6620.0, 3800.0],
    [-7100.0, 3860.0],
    [-7400.0, 3810.0],
    [-7600.0, 3680.0],
    [-7720.0, 3440.0],
    [-7760.0, 3180.0],
    [-7690.0, 2930.0],
    [-7520.0, 2740.0],
    [-7390.0, 2480.0],
    [-7360.0, 2140.0],
    [-7280.0, 1560.0],
    [-7360.0, 1480.0],
    [-7920.0, 1440.0],
    [-8080.0, 1760.0],
    [-8280.0, 1900.0],
    [-8420.0, 2240.0],
    [-8560.0, 2220.0],
    [-8720.0, 1960.0],
    [-8800.0, 2020.0],
    [-8920.0, 1880.0],
    [-9160.0, 1800.0],
    [-9140.0, 1660.0],
    [-8840.0, 1420.0],
    [-8920.0, 1260.0],
    [-8600.0, 1140.0],
    [-8700.0, 1020.0],
    [-8600.0, 720.0],
    [-8820.0, 540.0],
    [-8820.0, 360.0],
    [-8580.0, 280.0],
    [-8360.0, 80.0],
    [-7860.0, 20.0],
    [-7720.0, 220.0],
    [-7600.0, 240.0],
    [-7480.0, 160.0],
    [-7160.0, 240.0],
    [-6360.0, 240.0],
    [-6220.0, 80.0],
    [-5860.0, 300.0],
    [-5700.0, 200.0],
    [-5400.0, 260.0],
    [-5320.0, 180.0],
    [-5420.0, 60.0],
    [-5680.0, 20.0],
    [-5840.0, -100.0],
    [-6060.0, -140.0],
    [-6220.0, 20.0],
    [-6420.0, -200.0],
    [-6720.0, -240.0],
    [-7060.0, -780.0],
    [-6900.0, -940.0],
    [-6920.0, -1200.0],
];
const BAY: [[f32; 2]; 22] = [
    [-5820.0, 1380.0],
    [-6000.0, 1620.0],
    [-6020.0, 2100.0],
    [-6200.0, 2300.0],
    [-6380.0, 2180.0],
    [-6480.0, 1960.0],
    [-6600.0, 2040.0],
    [-6640.0, 2280.0],
    [-6580.0, 2340.0],
    [-6800.0, 2560.0],
    [-6720.0, 2660.0],
    [-6580.0, 2660.0],
    [-6440.0, 2540.0],
    [-6480.0, 2360.0],
    [-6360.0, 2420.0],
    [-6220.0, 2320.0],
    [-6100.0, 2560.0],
    [-6020.0, 2480.0],
    [-6080.0, 2400.0],
    [-5800.0, 2260.0],
    [-5800.0, 2040.0],
    [-5560.0, 1740.0],
];
const LAKES: [&[[f32; 2]]; 2] = [
    &[
        [-3760.0, 620.0],
        [-3640.0, 640.0],
        [-3480.0, 840.0],
        [-3540.0, 1040.0],
        [-3620.0, 1000.0],
        [-3560.0, 860.0],
        [-3660.0, 780.0],
        [-3800.0, 780.0],
    ],
    &[
        [-6660.0, 2360.0],
        [-6480.0, 2440.0],
        [-6420.0, 2600.0],
        [-6520.0, 2620.0],
        [-6760.0, 2860.0],
        [-6820.0, 3060.0],
        [-6780.0, 3180.0],
        [-6540.0, 3360.0],
        [-6580.0, 3460.0],
        [-6540.0, 3580.0],
        [-6600.0, 3640.0],
        [-6640.0, 3600.0],
        [-6780.0, 3660.0],
        [-6880.0, 3620.0],
        [-6920.0, 3680.0],
        [-7140.0, 3620.0],
        [-7260.0, 3720.0],
        [-7400.0, 3600.0],
        [-7420.0, 3480.0],
        [-7100.0, 3180.0],
        [-7060.0, 3200.0],
        [-6800.0, 2880.0],
        [-6740.0, 2680.0],
        [-6880.0, 2560.0],
        [-6840.0, 2480.0],
        [-6740.0, 2480.0],
    ],
];
/// The shore west of Rockport from north to south, with the mouths of its two rivers. The canyon road ends on it. The land
/// goes on to the east of [`INLAND`].
const WEST: [[f32; 2]; 26] = [
    [-1430.0, 6200.0],
    [-1560.0, 5300.0],
    [-1500.0, 4700.0],
    [-1650.0, 4000.0],
    [-1580.0, 3300.0],
    [-1800.0, 2700.0],
    [-2080.0, 2150.0],
    [-2050.0, 1500.0],
    [-1880.0, 1080.0],
    [-1700.0, 860.0],
    [-1400.0, 880.0],
    [-1200.0, 945.0],
    [-1200.0, 850.0],
    [-1450.0, 760.0],
    [-1640.0, 700.0],
    [-1700.0, 500.0],
    [-1500.0, 200.0],
    [-1600.0, -200.0],
    [-1500.0, -390.0],
    [-1200.0, -415.0],
    [-1200.0, -550.0],
    [-1420.0, -570.0],
    [-1640.0, -680.0],
    [-1480.0, -1200.0],
    [-1530.0, -1650.0],
    [-1400.0, -2700.0],
];
const INLAND: f32 = -1190.0;
const FAR_EAST: f32 = 9000.0;
/// A side is looked at in pieces of this length: only a piece with land on one side of it and water on the other is coast.
const PIECE: f32 = 40.0;
const BESIDE: f32 = 12.0;

/// The pieces of the coast, each from one place to the next.
pub struct Shores(Vec<[[f32; 2]; 2]>);

impl Shores {
    pub fn new() -> Self {
        let sides = |shape: &'static [[f32; 2]]| shape.iter().zip(shape.iter().cycle().skip(1)).map(|(a, b)| [*a, *b]);
        let mut all: Vec<_> = sides(&PALMONT).chain(sides(&BAY)).chain(LAKES.into_iter().flat_map(sides)).collect();
        all.extend(WEST.windows(2).map(|pair| [pair[0], pair[1]]));
        let pieces = all.into_iter().flat_map(|[a, b]| {
            let count = ((b[0] - a[0]).hypot(b[1] - a[1]) / PIECE).ceil().max(1.0) as usize;
            let place = move |i: usize| [0, 1].map(|axis| a[axis] + (b[axis] - a[axis]) * i as f32 / count as f32);
            (0..count).map(move |i| [place(i), place(i + 1)])
        });
        Self(pieces.filter(is_coast).collect())
    }

    /// How far inland a place is, metres; below zero it lies in the water.
    pub fn inland(&self, p: [f32; 2]) -> f32 {
        let near = self.0.iter().map(|piece| away(p, piece)).fold(f32::INFINITY, f32::min).sqrt();
        match is_land(p) {
            true => near,
            false => -near,
        }
    }
}

fn is_land(p: [f32; 2]) -> bool {
    if p[0] > INLAND {
        return true;
    }
    let palmont = holds(&PALMONT, p) && !holds(&BAY, p);
    (palmont || is_east_of_the_shore(p)) && !LAKES.iter().any(|lake| holds(lake, p))
}

fn is_coast([a, b]: &[[f32; 2]; 2]) -> bool {
    let length = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-3);
    let out = [(b[1] - a[1]) / length * BESIDE, (a[0] - b[0]) / length * BESIDE];
    let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    middle[0] < INLAND - BESIDE
        && is_land([middle[0] + out[0], middle[1] + out[1]]) != is_land([middle[0] - out[0], middle[1] - out[1]])
}

fn is_east_of_the_shore(p: [f32; 2]) -> bool {
    let closing = [[FAR_EAST, WEST[WEST.len() - 1][1]], [FAR_EAST, WEST[0][1]]];
    let shape: Vec<_> = WEST.into_iter().chain(closing).collect();
    holds(&shape, p)
}

/// Whether `p` lies in a shape, whichever way round its corners go.
fn holds(shape: &[[f32; 2]], p: [f32; 2]) -> bool {
    let ends = shape.iter().zip(shape.iter().cycle().skip(1));
    let crossed = ends
        .filter(|(a, b)| (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]));
    crossed.count() % 2 == 1
}

/// The square of the distance from `p` to a piece.
fn away(p: [f32; 2], [a, b]: &[[f32; 2]; 2]) -> f32 {
    let along = [b[0] - a[0], b[1] - a[1]];
    let by = [p[0] - a[0], p[1] - a[1]];
    let length = along[0] * along[0] + along[1] * along[1];
    let t = ((by[0] * along[0] + by[1] * along[1]) / length.max(1e-6)).clamp(0.0, 1.0);
    (by[0] - along[0] * t).powi(2) + (by[1] - along[1] * t).powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cities_are_land_and_the_bridge_crosses_water() {
        let shores = Shores::new();
        for land in [[-6000.0, 900.0], [-4000.0, 2000.0], [-1500.0, 1400.0], [2000.0, 2000.0], [-1300.0, 3000.0]] {
            assert!(shores.inland(land) > 0.0, "{land:?}");
        }
        for water in [[-2600.0, 1300.0], [-5900.0, 1900.0], [-3560.0, 800.0], [-7000.0, -2500.0], [-1300.0, -480.0]] {
            assert!(shores.inland(water) < 0.0, "{water:?}");
        }
        assert!((shores.inland([-9860.0, 1800.0]) + 700.0).abs() < 1.0, "the point furthest west");
    }

    #[test]
    fn no_piece_of_the_coast_lies_in_the_water_or_on_the_land() {
        assert!(Shores::new().0.iter().all(is_coast));
        assert!(!is_coast(&[[-2600.0, 1300.0], [-2640.0, 1300.0]]));
    }
}

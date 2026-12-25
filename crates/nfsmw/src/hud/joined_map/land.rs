//! The land and the water round the two cities, the way Rockport's picture shows them: greys by the height of the ground, a
//! dark sea that is lighter and full of spray along the coast, and the bright line of the coast. The heights are those of the
//! roads.

use super::field::{Field, chance, waves};
use super::look::{Colour, GREYS, Look, mix};
use super::shores::Shores;

/// The height each grey but the first begins at, metres.
const RISES: [f32; GREYS - 1] = [62.0, 95.0, 130.0, 165.0, 205.0];
/// How much of each colour of the deep sea there is more of beside the coast, and how far out that goes, metres.
const SHALLOW: Colour = [1.25, 1.8, 1.95];
const SHELF: f32 = 420.0;
/// Half the width of the line of the coast.
const COAST_M: f32 = 3.6;
/// The spray beside the coast, a little lighter or darker in every pixel: the least and the most of the coast's colour in it,
/// and how far out it goes, metres.
const SPRAY: [f32; 2] = [0.16, 0.74];
const SPRAY_OUT: f32 = 125.0;
/// The waves of the coast and of the edges between the greys: their length and how far they reach, metres.
const COAST_WAVES: [[f32; 2]; 4] = [[38.0, 6.0], [85.0, 11.0], [190.0, 18.0], [460.0, 26.0]];
const WAVES_REACH: f32 = 61.0;
const HEIGHT_WAVES: [f32; 2] = [420.0, 5.0];
/// The land rises by so much a metre from the coast, as far in as this.
const BEACH: [f32; 2] = [0.06, 500.0];
/// How far apart the coast and the heights are known, and how near a road has to be to count fully for the height.
const COAST_STEP: f32 = 40.0;
const HEIGHT_STEP: f32 = 130.0;
const NEAR: f32 = 80.0;
/// The road places looked at for a height, evenly picked: the network has far more than the soft shapes need.
const PLACES: usize = 1500;

pub struct Land {
    pub look: Look,
    coast: Field,
    height: Field,
    /// Metres a drop of the spray is wide.
    grain: f32,
}

impl Land {
    /// The pixels of Rockport's picture in the game, metres.
    pub const GRAIN: f32 = 6.5;

    /// The land over the box `bounds`, with the places of the roads and their heights. `grain` is the size of the pixels of
    /// Rockport's picture, metres.
    pub fn new(bounds: [[f32; 2]; 2], roads: &[[f32; 3]], look: Look, grain: f32) -> Self {
        let shores = Shores::new();
        let every = roads.len().div_ceil(PLACES).max(1);
        let places: Vec<_> = roads.iter().step_by(every).collect();
        let height = |p: [f32; 2]| {
            let (sum, weights) = places.iter().fold((0.0, 0.0), |(sum, weights), at| {
                let weight = 1e6 / (NEAR + (at[0] - p[0]).hypot(at[1] - p[1])).powi(4);
                (sum + at[2] * weight, weights + weight)
            });
            sum / f32::max(weights, f32::MIN_POSITIVE)
        };
        let coast = Field::new(bounds, COAST_STEP, |p| shores.inland(p));
        Self { look, coast, height: Field::new(bounds, HEIGHT_STEP, height), grain }
    }

    /// The colour of a place on a picture with pixels of `pixel` metres. The land there may be that of `beside`.
    pub fn colour(&self, p: [f32; 2], pixel: f32, beside: Option<Colour>) -> Colour {
        let even = self.coast.at(p);
        if even < -SHELF - WAVES_REACH {
            return self.look.deep;
        }
        let inland = even + COAST_WAVES.iter().map(|[size, by]| waves(p, *size) * by).sum::<f32>();
        let line = ((COAST_M - inland.abs()) / pixel + 0.5).clamp(0.0, 1.0);
        if inland < 0.0 {
            return mix(self.water(p, -inland), self.look.coast, line);
        }
        let height = self.height.at(p) + inland.min(BEACH[1]) * BEACH[0] + waves(p, HEIGHT_WAVES[0]) * HEIGHT_WAVES[1];
        let own = || [self.look.greys[RISES.partition_point(|rise| *rise <= height)]; 3];
        mix(beside.unwrap_or_else(own), self.look.coast, line)
    }

    fn water(&self, p: [f32; 2], out: f32) -> Colour {
        let deep = self.look.deep;
        let beside = 1.0 - (out / SHELF).min(1.0);
        let colour = std::array::from_fn(|i| deep[i] * (1.0 + (SHALLOW[i] - 1.0) * beside * beside));
        let near = 1.0 - (out / SPRAY_OUT).min(1.0);
        let drop = chance(p.map(|v| (v / self.grain).floor() as i32));
        mix(colour, self.look.coast, near * near.sqrt() * (SPRAY[0] + (SPRAY[1] - SPRAY[0]) * drop * drop))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn land() -> Land {
        // A road up a hill, in the middle of Palmont.
        let roads: Vec<_> = (0..40).map(|i| [-6500.0 + i as f32 * 50.0, 900.0, i as f32 * 6.0]).collect();
        Land::new([[-10_000.0, -3000.0], [-900.0, 5500.0]], &roads, Look::default(), 6.5)
    }

    #[test]
    fn high_land_is_lighter_and_the_open_sea_is_one_colour() {
        let land = land();
        let grey = |x: f32| land.colour([x, 900.0], 3.0, None)[0];
        assert!(grey(-6500.0) < grey(-5500.0) && grey(-5500.0) < grey(-4550.0));
        assert_eq!(land.colour([-9900.0, -2900.0], 3.0, None), land.look.deep);
        let [r, _, b] = land.colour([-2850.0, 1300.0], 3.0, None);
        assert!(b > r * 2.0 && b > land.look.deep[2], "the water beside the shore is a lighter blue");
    }

    #[test]
    fn the_land_takes_the_colour_beside_it() {
        let land = land();
        let theirs = [63.0, 61.0, 63.0];
        assert_eq!(land.colour([-5500.0, 900.0], 3.0, Some(theirs)), theirs);
        assert_eq!(land.colour([-9900.0, -2900.0], 3.0, Some(theirs)), land.look.deep, "the sea stays the sea");
    }
}

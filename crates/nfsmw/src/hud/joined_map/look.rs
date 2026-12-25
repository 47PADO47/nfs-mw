//! The colours of Rockport's own map, read off its picture: a mod may bring a sharper one with other greys and another sea,
//! and what is drawn beside it has to look the same.

pub type Colour = [f32; 3];

/// The greys of the land from the low one up.
pub const GREYS: usize = 6;
/// Colours closer to each other than this are a grey, further apart by [`BLUE`] or more water.
const GREY: f32 = 9.0;
const BLUE: f32 = 15.0;
/// The parts of the picture a grey has to have to be one of the land's, and the roads' to be theirs.
const LAND_PART: f32 = 0.015;
const ROAD_PART: f32 = 0.03;
/// The least step between two greys, and from the land's lightest to the roads'.
const STEP: usize = 5;
const ABOVE: usize = 20;
/// Darker is the edge of a road.
const BLACK: usize = 12;
/// The lightest part of the water is its coast.
const COAST_PART: f32 = 0.03;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub greys: [f32; GREYS],
    pub road: f32,
    /// The sea far out, and the line of the coast.
    pub deep: Colour,
    pub coast: Colour,
}

/// The game's own.
impl Default for Look {
    fn default() -> Self {
        Self {
            greys: [41.0, 51.0, 62.0, 74.0, 88.0, 100.0],
            road: 139.0,
            deep: [8.0, 29.0, 46.0],
            coast: [133.0, 193.0, 204.0],
        }
    }
}

impl Look {
    /// The look of a picture's RGBA pixels. What it does not have stays the game's own.
    pub fn of(rgba: &[u8]) -> Self {
        let own = Self::default();
        let colours = rgba.as_chunks::<4>().0.iter().map(|&[r, g, b, _]| [r, g, b].map(f32::from));
        let mut parts = [0.0f32; 256];
        let mut water = Vec::new();
        for colour in colours {
            if spread(colour) <= GREY {
                parts[colour[1] as usize] += 4.0 / rgba.len() as f32;
            }
            if colour[2] - colour[0] >= BLUE {
                water.push(colour);
            }
        }
        // The formats of textures scatter one grey over its neighbours.
        let near = |at: usize| parts[at.saturating_sub(2)..(at + 3).min(256)].iter().sum::<f32>();
        let peaks = (BLACK..250).filter(|&at| {
            let around = (at - STEP + 1..at + STEP).filter(|other| *other != at);
            around.into_iter().all(|other| (parts[at], other) > (parts[other], at))
        });
        let peaks: Vec<usize> = peaks.collect();
        let Some(road) = peaks.iter().copied().rfind(|&at| near(at) >= ROAD_PART) else { return own };
        let land: Vec<f32> = peaks
            .into_iter()
            .filter(|&at| at + ABOVE <= road && near(at) >= LAND_PART)
            .map(|at| at as f32)
            .take(GREYS)
            .collect();
        let &[low, .., high] = land.as_slice() else { return own };
        let step = (high - low) / (land.len() - 1) as f32;
        let greys = std::array::from_fn(|i| match land.get(i) {
            Some(grey) => *grey,
            None => high + step * (i + 1 - land.len()) as f32,
        });
        Self {
            greys,
            road: road as f32,
            deep: most(&water).unwrap_or(own.deep),
            coast: light(water).unwrap_or(own.coast),
        }
    }

    pub fn road(&self) -> Colour {
        [self.road; 3]
    }

    /// How much of a road a colour of the picture is, 0 to 1.
    pub fn road_in(&self, colour: Colour) -> f32 {
        if !is_grey(colour) {
            return 0.0;
        }
        let least = (self.road + self.greys[GREYS - 3]) / 2.0;
        ((colour[1] - least) / (self.road - least) * 1.2).clamp(0.0, 1.0)
    }

    /// The land a colour of the picture shows: its water is low land, its roads are the lightest.
    pub fn land_in(&self, colour: Colour) -> Colour {
        match is_grey(colour) {
            true => colour.map(|v| v.clamp(self.greys[0], self.greys[3])),
            false => [self.greys[0]; 3],
        }
    }
}

/// The colour most of `colours` have.
fn most(colours: &[Colour]) -> Option<Colour> {
    let mut counts = std::collections::HashMap::<[u8; 3], usize>::new();
    colours.iter().for_each(|colour| *counts.entry(colour.map(|v| v as u8)).or_default() += 1);
    counts.into_iter().max_by_key(|(colour, count)| (*count, *colour)).map(|(colour, _)| colour.map(f32::from))
}

/// The middle of the lightest of `colours`.
fn light(mut colours: Vec<Colour>) -> Option<Colour> {
    let light = |c: &Colour| c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
    colours.sort_by(|a, b| light(b).total_cmp(&light(a)));
    let count = (colours.len() as f32 * COAST_PART).ceil() as usize;
    let sum = colours.iter().take(count).fold([0.0; 3], |sum, c| [0, 1, 2].map(|i| sum[i] + c[i]));
    (count > 0).then(|| sum.map(|v| v / count as f32))
}

fn is_grey(colour: Colour) -> bool {
    spread(colour) <= (GREY + BLUE) / 2.0
}

fn spread([r, g, b]: Colour) -> f32 {
    r.max(g).max(b) - r.min(g).min(b)
}

pub fn mix(a: Colour, b: Colour, part: f32) -> Colour {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_look_is_read_off_a_picture() {
        let pixels = |colour: [u8; 3], count: usize| [colour[0], colour[1], colour[2], 255].repeat(count);
        // The colours of a sharper picture, with the parts of them it has.
        let parts = [
            ([21, 21, 21], 150),
            ([30, 30, 30], 245),
            ([40, 40, 40], 110),
            ([51, 51, 51], 20),
            ([98, 98, 98], 84),
            ([0, 0, 0], 115),
            ([0, 11, 23], 260),
            ([47, 189, 216], 16),
        ];
        let rgba: Vec<u8> = parts.into_iter().flat_map(|(colour, count)| pixels(colour, count)).collect();
        let look = Look::of(&rgba);
        assert_eq!(
            look,
            Look {
                greys: [21.0, 30.0, 40.0, 51.0, 61.0, 71.0],
                road: 98.0,
                deep: [0.0, 11.0, 23.0],
                coast: [47.0, 189.0, 216.0]
            }
        );
        assert_eq!([98.0, 40.0].map(|v| look.road_in([v; 3])), [1.0, 0.0]);
        assert_eq!(look.road_in(look.coast), 0.0);
        assert_eq!((look.land_in([98.0; 3]), look.land_in(look.deep)), ([51.0; 3], [21.0; 3]));
    }

    #[test]
    fn a_picture_with_nothing_on_it_has_the_games_look() {
        assert_eq!(Look::of(&[9, 9, 9, 255].repeat(20)), Look::default());
        assert_eq!(Look::of(&[]), Look::default());
    }
}

//! The parts of Carbon's track that are joined, and where each goes: the city, and the canyon road that leads to it.

use std::collections::HashSet;

use blackbox_streaming::VisibleSections;

use super::OFFSET;

/// A part of Carbon's own map that keeps together. The parts lie kilometres apart there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    City,
    Canyon,
}

/// The city in Carbon's map (low and high corner): the other canyons, the test areas and the prologue's district lie outside.
/// It has to hold the middle of every zone its roads cross: where a road has no zone the game stays in the last one, and what
/// the road leads to is missing until the next begins. Three zones at the west shore have theirs at x 185 to 360.
const CITY: [[f32; 2]; 2] = [[0.0, -2700.0], [6900.0, 4300.0]];
/// The lower half of one of the canyons, from the bend where the road from Rockport comes in down to the shore.
const CANYON: [[f32; 2]; 2] = [[-800.0, 10_700.0], [1400.0, 11_900.0]];
/// How far the canyon moves (x, y, height).
const CANYON_OFFSET: [f32; 3] = [-1604.01, -9852.61, 33.0];
/// The canyon road that is driven: it ends north of where the exit from Rockport meets it, and west of where the bridge to
/// Palmont leaves it.
const CANYON_ROAD: [[f32; 2]; 2] = [[-215.0, 10_700.0], [1400.0, 11_755.0]];
/// Everything of Carbon's map that stays with the city lies south of this.
const NORTH: f32 = 7000.0;

impl Part {
    /// The part that whatever stands at `own`, in Carbon's own map, moves with.
    pub fn at(own: [f32; 2]) -> Self {
        match own[1] > NORTH {
            true => Self::Canyon,
            false => Self::City,
        }
    }

    pub fn offset(self) -> [f32; 3] {
        match self {
            Self::City => OFFSET,
            Self::Canyon => CANYON_OFFSET,
        }
    }

    /// Whether a zone at `own` is one of those that are joined.
    pub fn holds(self, own: [f32; 2]) -> bool {
        let bounds = match self {
            Self::City => CITY,
            Self::Canyon => CANYON,
        };
        within(bounds, own)
    }

    /// Whether a road at `own` is one of those that are joined.
    pub fn drives(self, own: [f32; 2]) -> bool {
        let bounds = match self {
            Self::City => CITY,
            Self::Canyon => CANYON_ROAD,
        };
        within(bounds, own)
    }

    /// Whether what a car touches is there at `place`, in this world: everywhere but over Rockport.
    pub fn is_felt_at(self, place: [f32; 2]) -> bool {
        match self {
            Self::City => true,
            Self::Canyon => within(CANYON_ZONES, place),
        }
    }

    /// The part section `number` belongs to, when the canyon's are `canyon`.
    pub fn of(number: i16, canyon: &HashSet<i16>) -> Self {
        match canyon.contains(&number) {
            true => Self::Canyon,
            false => Self::City,
        }
    }

    pub const ALL: [Self; 2] = [Self::City, Self::Canyon];
}

fn within([low, high]: [[f32; 2]; 2], own: [f32; 2]) -> bool {
    (0..2).all(|axis| (low[axis]..=high[axis]).contains(&own[axis]))
}

/// Where the canyon's zones hold, in this world. Rockport's own zones reach over the empty land it stands on and keep the
/// rest.
const CANYON_ZONES: [[f32; 2]; 2] = [[-2544.0, 900.0], [-620.0, 2160.0]];

/// Cuts the zone of the canyon with the border `points`, in this world, to its place there.
pub fn cut_zone(points: &mut Vec<[f32; 2]>) {
    let [low, high] = CANYON_ZONES;
    for (axis, limit, sign) in [(0, low[0], 1.0), (0, high[0], -1.0), (1, low[1], 1.0), (1, high[1], -1.0)] {
        let inside = |p: [f32; 2]| (p[axis] - limit) * sign;
        let old = std::mem::take(points);
        for (at, &b) in old.iter().enumerate() {
            let a = old[(at + old.len() - 1) % old.len()];
            let (from, to) = (inside(a), inside(b));
            if from * to < 0.0 {
                let t = from / (from - to);
                points.push([0, 1].map(|i| a[i] + (b[i] - a[i]) * t));
            }
            if to >= 0.0 {
                points.push(b);
            }
        }
    }
}

/// The sections only zones of the canyon list, in Carbon's own numbers.
pub fn canyon_sections(visible: &VisibleSections) -> HashSet<i16> {
    let listed = |part: Part| -> HashSet<i16> {
        let zones =
            visible.drivable.iter().filter(|d| visible.boundary(d.section).is_some_and(|b| part.holds(b.centre)));
        zones.flat_map(|d| d.visible.iter().copied().chain([d.section])).collect()
    };
    &listed(Part::Canyon) - &listed(Part::City)
}

/// Whether a zone at `own` is in one of the parts.
pub fn joined(own: [f32; 2]) -> bool {
    Part::ALL.iter().any(|part| part.holds(own))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_moves_with_the_part_it_is_in() {
        for part in Part::ALL {
            let [low, high] = match part {
                Part::City => CITY,
                Part::Canyon => CANYON,
            };
            assert!([low, high].iter().all(|&p| Part::at(p) == part && part.holds(p) && joined(p)));
        }
        assert!(!joined([-2000.0, 5600.0]));
        assert!(joined([185.0, 1832.0]), "the zone farthest west in the city");
        assert!(!joined([-1151.0, 7877.0]) && !joined([-1531.0, 2228.0]), "the nearest zones of Carbon's other places");
    }
}

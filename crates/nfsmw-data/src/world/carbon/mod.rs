//! The city of NFS: Carbon joined to Rockport as one world (`docs/specs/carbon-world.md`). Off unless the player points the
//! game at a Carbon install.
//!
//! Carbon's track has the same tables as this game's, so its city is read with its own layouts, moved west of Rockport and
//! appended to the [`WorldIndex`]: its sections stream, its zones choose what is drawn and its roads carry traffic like
//! Rockport's. Nothing of Rockport's own tables changes. One of Carbon's canyons leads there from Rockport; the others and its
//! other separate areas are left out.

mod backdrop;
mod backs;
mod breakers;
mod bridge;
mod cards;
mod heights;
mod install;
mod model;
mod parked;
mod part;
mod pieces;
mod place;
mod props;
mod races;
mod road_picture;
mod roads;
mod source;
mod track;
mod walls;
mod zones;

pub use cards::is_halo;
pub use install::{SPEC, open_install};
pub use model::GLOWS_AT_NIGHT;
pub use races::{CityRaces, REGION};
pub use road_picture::RoadPicture;
pub use source::CarbonSections;
pub use track::CarbonCity;

/// How far Palmont lies from where its files put it, metres in map space (x, y, height).
pub const OFFSET: [f32; 3] = [-9500.0, 0.0, 0.0];

/// Whether `place` (x, y of the map) is in the city, when the city is joined.
pub fn is_in_city(place: [f32; 2]) -> bool {
    part::Part::City.holds([place[0] - OFFSET[0], place[1] - OFFSET[1]])
}

/// Everything west of this is Carbon's; Rockport ends well before it.
const BORDER: f32 = -3000.0;
/// What Palmont's places are moved by to look up this game's maps of the weather, so that it lies over Rockport.
const OVER_ROCKPORT: f32 = 8000.0;

/// Where in Rockport's weather maps a place of the joined world has its weather. Rockport's places are their own.
pub fn weather_place([x, y]: [f32; 2]) -> [f32; 2] {
    match x < BORDER {
        true => [x + OVER_ROCKPORT, y],
        false => [x, y],
    }
}

/// The land and the sea with the road between the cities, from the end of its tunnel to the first houses of Palmont: low and
/// high corner. Rockport has no road there.
const BETWEEN: [[f32; 2]; 2] = [[-3560.0, 900.0], [-620.0, 2250.0]];

/// Whether a place is on the way between the cities, where nothing but its road can be driven on.
pub fn between_the_cities(p: [f32; 2]) -> bool {
    let [low, high] = BETWEEN;
    (0..2).all(|i| (low[i]..high[i]).contains(&p[i]))
}

mod shelter;

#[cfg(test)]
mod drive_tests;
#[cfg(test)]
mod install_tests;
#[cfg(test)]
mod police_tests;
#[cfg(test)]
mod zone_tests;

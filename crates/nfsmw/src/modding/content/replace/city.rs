//! Sets that hold in one city only (`city = "palmont"`): which section belongs to which city, and the models of the shared sets.
//!
//! Rockport and Palmont use the same names for many models. A tile holds its own models, so there a city's replacement simply takes the
//! place of the game's. The shared sets hold one model per name for the whole world: there it is put beside the game's, under a name
//! hash of its own ([`City::key`]), and what stands in a section of that city looks for that one first ([`mesh_key`]).

use std::sync::{Arc, RwLock};

use blackbox_solid::Solid;
use blackbox_streaming::StreamingSection;
use blackbox_streaming::visible::JOINED;

use super::active::Active;
use super::fit::Frame;
use super::settle::Site;

/// A city of the joined world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum City {
    Rockport,
    Palmont,
}

impl City {
    /// The city a manifest calls `name`.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "rockport" => Some(Self::Rockport),
            "palmont" => Some(Self::Palmont),
            _ => None,
        }
    }

    /// The hash this city's own replacement of the shared model `hash` is kept by.
    fn key(self, hash: u32) -> u32 {
        let salt = match self {
            Self::Rockport => 0x5243_4B50,
            Self::Palmont => 0x504C_4D54,
        };
        hash.rotate_left(11).wrapping_mul(0x9E37_79B1) ^ salt
    }
}

/// Where a section is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Place {
    /// `None` when no world with cities is open, or for the pack of a mod.
    pub(super) city: Option<City>,
    /// It is one of the shared sets, whose models the whole world uses.
    pub(super) shared: bool,
}

impl Place {
    const NOWHERE: Self = Self { city: None, shared: false };

    fn read(section: &StreamingSection) -> Self {
        let city = match section.number >= JOINED {
            true => City::Palmont,
            false => City::Rockport,
        };
        Self { city: Some(city), shared: !section.is_spatial() }
    }

    /// The place of the section with this index in the open world.
    pub(super) fn of(index: usize) -> Self {
        let places = PLACES.read().ok().and_then(|places| places.clone());
        places.and_then(|places| places.get(index).copied()).unwrap_or(Self::NOWHERE)
    }
}

/// The place of each section of the open world.
static PLACES: RwLock<Option<Arc<[Place]>>> = RwLock::new(None);

/// Tell the sets the sections of the world that opens, before they stream.
pub fn set_cities(sections: &[StreamingSection]) {
    if let Ok(mut places) = PLACES.write() {
        *places = Some(sections.iter().map(Place::read).collect());
    }
}

/// The hash the model `hash` of the shared sets has for what stands in section `section`, when a set in effect replaces it in that city
/// only.
pub fn mesh_key(section: usize, hash: u32) -> Option<u32> {
    let active = super::active()?;
    if active.city_models.is_empty() {
        return None;
    }
    let city = Place::of(section).city?;
    active.city_models.contains_key(&(city, hash)).then(|| city.key(hash))
}

/// The hashes the model `hash` may be kept by for what stands in section `section`: its city's own first, if it has one, then the game's.
pub fn mesh_keys(section: usize, hash: u32) -> impl Iterator<Item = u32> {
    mesh_key(section, hash).into_iter().chain([hash])
}

impl Active {
    /// The city whose own replacement `solid` gets in `place`.
    pub(super) fn own_city(&self, solid: &Solid, place: Place) -> Option<City> {
        place.city.filter(|city| !place.shared && self.city_models.contains_key(&(*city, solid.name_hash)))
    }

    /// The cities' own replacements of the models of a shared set, to put beside them. Either city's shared sets can hold the model,
    /// so both cities' replacements are made from the first that has it.
    pub(super) fn city_solids<'a>(
        &'a self,
        solids: &'a [Solid],
        place: Place,
        site: &'a Site<'a>,
    ) -> impl Iterator<Item = Solid> + 'a {
        let cities = [City::Rockport, City::Palmont].into_iter().filter(move |_| place.shared);
        cities.flat_map(move |city| {
            solids.iter().filter_map(move |solid| {
                let entry = self.city_models.get(&(city, solid.name_hash))?;
                let mut own = self.replacement(Some(city), entry, solid, Frame::Local, site)?;
                own.name_hash = city.key(solid.name_hash);
                Some(own)
            })
        })
    }
}

#[cfg(test)]
#[path = "city_tests.rs"]
mod tests;

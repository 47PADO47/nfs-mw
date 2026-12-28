//! The installed car a mod car drives or sounds like: `handling` and `sound` of its manifest
//! (docs/modding/car-stats.md "Driving like an installed car", docs/modding/car-sound.md).
//!
//! A car with `handling` has no stats of its own. Wherever the game looks a car up in its vehicle data it asks
//! [`handling_record`] for the name to look up: the mod car's own folder, or the installed car it names.

use blackbox_carparts::CarTypeInfo;

/// The installed cars a mod car borrows its data from, by type name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Original {
    /// The car whose vehicle data the car drives with, in place of `[stats]`.
    pub handling: Option<String>,
    /// The car whose engine, shift, turbo and collision sounds it has, in place of recordings of its own.
    pub sound: Option<String>,
}

impl Original {
    /// The first of the named cars that is not one of `stock`, the cars of the install.
    pub(super) fn missing(&self, stock: &[CarTypeInfo]) -> Option<&str> {
        let installed = |name: &str| stock.iter().any(|car| car.type_name.eq_ignore_ascii_case(name));
        [&self.handling, &self.sound].into_iter().flatten().map(String::as_str).find(|name| !installed(name))
    }
}

/// The installed car the mod car in `folder` drives like. `None` for any other car.
pub fn handling(folder: &str) -> Option<&'static str> {
    super::find_in(super::published(), folder).and_then(|car| car.original.handling.as_deref())
}

/// The installed car the mod car in `folder` sounds like. `None` for any other car.
pub fn sound(folder: &str) -> Option<&'static str> {
    super::find_in(super::published(), folder).and_then(|car| car.original.sound.as_deref())
}

/// The name under which the vehicle data of car `name` is found: the installed car a mod car drives like, else `name`.
pub fn handling_record(name: &str) -> &str {
    handling(name).unwrap_or(name)
}

/// Whether the car in `folder` is a mod car with its own recordings, or none: not one that sounds like an installed car.
pub fn has_own_sound(folder: &str) -> bool {
    super::is_mod_car(folder) && sound(folder).is_none()
}

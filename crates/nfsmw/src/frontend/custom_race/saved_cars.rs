//! The player's own cars in the car select: what the career garage and My Cars saved, as the menus show it and the race drives
//! it (`docs/specs/custom-race.md` section 5).

use nfsmw_career::carlot;
use nfsmw_data::car::physics::PerformancePackage;

use crate::career::{Career, CareerHandle};
use crate::frontend::career_screens::car_lot_bars::installed_package;
use crate::frontend::look::CarLook;
use crate::garage::{my_cars, presets};

/// One saved car.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedCar {
    /// The slot the race loads the car from (`my_cars::load`).
    pub id: String,
    /// The catalogue name or the folder of the car.
    pub car: String,
    pub look: CarLook,
    pub package: PerformancePackage,
}

/// The cars `career` owns, in the order of its garage.
pub fn owned(career: &Career) -> Vec<SavedCar> {
    let cars = career.stable.cars.iter().filter(|car| !car.is_free() && car.is_owned());
    cars.filter_map(|car| {
        let lot = carlot::by_frontend_key(&career.data.cars, car.frontend_key)?;
        Some(SavedCar {
            id: my_cars::career_id(car.handle),
            car: lot.name.clone(),
            look: CarLook::of_handle(career, car.handle),
            package: installed_package(&career.stable, car.handle),
        })
    })
    .collect()
}

/// The cars of My Cars: the player's own setups, and the ones an imported profile brought along.
pub fn customs() -> Vec<SavedCar> {
    let slots = my_cars::slots().unwrap_or_else(|error| {
        log::warn!("My Cars slots could not be read: {error:#}");
        Vec::new()
    });
    slots.into_iter().filter_map(custom).collect()
}

fn custom(slot: my_cars::Slot) -> Option<SavedCar> {
    let (look, package) = match &slot.setup {
        Some(setup) => {
            let package = presets::package(setup).unwrap_or_else(|error| {
                log::warn!("My Cars: the upgrades of {} do not read: {error:#}", slot.label);
                PerformancePackage::default()
            });
            (CarLook::my_car(&slot.car, &slot.id, setup), package)
        }
        None => {
            let handle = my_cars::native_handle(&slot.id)?;
            CareerHandle::shared()
                .with_loaded(|career| (CarLook::of_handle(career, handle), installed_package(&career.stable, handle)))?
        }
    };
    Some(SavedCar { id: slot.id, car: slot.car, look, package })
}

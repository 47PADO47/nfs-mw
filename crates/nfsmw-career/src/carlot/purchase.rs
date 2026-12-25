//! The purchase rules of the career car lot (`docs/specs/career-car-lot.md` section 3).
//!
//! The checks run in the spec's order: the car must be buyable at the stage (section 1), the price must not be above
//! the cash (3.1), the owned cars must be under the limit (3.2). Two checks the spec does not list are added after
//! those, both for a full table: a free career record (the stable has 25) and a free car slot (200).

use super::catalogue::{LotCar, LotState};
use super::{Limits, owned_count};
use crate::settings::{CareerSettings, PROLOGUE_STAGE};
use crate::stable::{CUSTOMIZATION_RECORD_LEN, CarRecord, CareerRecord, CustomizationRecord, Stable};

/// The dialog before a purchase (spec 3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PurchasePrompt {
    /// Stage 16, the prologue: a plain "Are you sure you wish to buy this car?".
    Confirm,
    /// Stage 15 or lower: Drive Now, Deliver or Cancel.
    DriveOrDeliver,
}

/// The prompt shown at `stage` (spec 3.3).
pub const fn prompt_for(stage: u8) -> PurchasePrompt {
    if stage >= PROLOGUE_STAGE {
        return PurchasePrompt::Confirm;
    }
    PurchasePrompt::DriveOrDeliver
}

/// How a purchase arrives (spec 3.4 and 3.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// Drive Now: the new car becomes the current car (spec 3.5).
    DriveNow,
    /// Deliver: the car goes to the Safe House and the current car does not change (spec 3.4).
    ///
    /// The prologue's plain confirm (stage 16) names no delivery. **[unconfirmed]** the caller passes `Deliver`
    /// there, the only choice that leaves the current car alone.
    Deliver,
}

/// Why a purchase was refused. The purchase changes nothing when it returns one of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PurchaseError {
    /// Not offered in the lot (class 3, or the for-sale flag false; spec 1). **[unconfirmed]** the spec does not
    /// state this as a refusal; the lot shows the car as not for sale.
    NotOffered,
    /// Locked at this stage (spec 1). **[unconfirmed]** the spec shows the car greyed but does not name the refusal.
    Locked,
    /// The price is above the cash (spec 3.1): "Not enough cash to buy this car!".
    NotEnoughCash,
    /// The owned career cars are at the limit (spec 3.2): "There's no more room in your Safe House."
    GarageFull,
    /// No free career record, or the limit on career records is reached (spec 3.2, the stable refuses at 25).
    NoCareerSlot,
    /// No free car slot in the stable (200 slots). Not in the spec.
    NoCarSlot,
    /// The preset of a pink slip is already in the stable.
    AlreadyOwned,
}

/// What a purchase created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Purchase {
    /// The handle of the new car.
    pub handle: u32,
    /// The car slot the record went to.
    pub car_slot: usize,
    /// The career record index the car points at.
    pub career_index: u8,
    /// The price taken from the cash.
    pub price: u32,
}

/// Buys `car` into the stable and charges the cash (spec section 3).
///
/// The new record copies the entry's keys and class bit, gets the owned flag, a fresh career record
/// ([`CareerRecord::new`]: strike limit 3, everything else 0, spec 3 and career-save 4.3) and the given customization
/// index. With [`Delivery::DriveNow`] the car becomes the settings' current car.
///
/// **[unconfirmed]** the flag word: the record gets the class mask and the owned flag as the stable writes owned
/// cars (`CarRecord::CLASS_MASK | CarRecord::FLAG_OWNED`), not only the entry's class bit the spec names.
/// **[unconfirmed]** the customization index: the spec says a free customization record is taken; the customization
/// slots are raw bytes in this crate, so the caller chooses the index. The preset default parts are not built here.
pub fn buy(
    settings: &mut CareerSettings,
    stable: &mut Stable,
    car: &LotCar,
    delivery: Delivery,
    customization_index: u8,
    limits: &Limits,
) -> Result<Purchase, PurchaseError> {
    check_offer(car, settings.stage)?;
    if car.price > settings.cash {
        return Err(PurchaseError::NotEnoughCash);
    }
    if owned_count(stable) >= limits.owned_cars {
        return Err(PurchaseError::GarageFull);
    }
    if used_career_records(stable) >= limits.career_records {
        return Err(PurchaseError::NoCareerSlot);
    }
    // The same car may be bought again: each one is a record of its own.
    let mut owned = car.clone();
    if stable.car_by_handle(car.handle).is_some() {
        owned.handle = free_handle(stable)?;
    }
    let (career_index, car_slot) = write_car(stable, &owned, customization_index, &CustomizationRecord::default())?;

    // The cash check above covers the price, so the spend cannot clamp.
    let paid = settings.spend_cash(car.price);
    debug_assert!(paid, "the cash check covers the price");
    if delivery == Delivery::DriveNow {
        settings.car_handle = owned.handle;
    }
    Ok(Purchase { handle: owned.handle, car_slot, career_index, price: car.price })
}

/// Adds the preset car `car` to the stable, the way a rival's pink slip gives it (`docs/specs/story-flow-2.md` F-25). The
/// record is the one [`buy`] writes, with `customization_index` as its customization record. No cash is taken, and the
/// offer, price and garage checks of a purchase do not apply. An already owned preset is
/// refused with [`PurchaseError::AlreadyOwned`] and nothing is written.
///
/// **[unconfirmed]** whether a full garage refuses a pink slip: the spec does not say, so the garage limit is not checked
/// here. The returned [`Purchase`] has a price of 0.
pub fn add_preset_car(stable: &mut Stable, car: &LotCar, customization_index: u8) -> Result<Purchase, PurchaseError> {
    if stable.owns_preset(car.handle) {
        return Err(PurchaseError::AlreadyOwned);
    }
    let mut owned = car.clone();
    let mut parts = CustomizationRecord::default();
    if let Some(template) = stable.car_by_handle(car.handle) {
        if template.is_owned()
            || template.flags & 0x18 == 0
            || template.vehicle_key != car.vehicle_key
            || template.frontend_key != car.frontend_key
        {
            return Err(PurchaseError::AlreadyOwned);
        }
        // Keep the bonus entry intact for other modes.
        owned.handle = free_handle(stable)?;
        parts = stable.customization_for_handle(car.handle).unwrap_or_default();
    }
    if stable.cars.iter().any(|c| !c.is_free() && c.customization_index == customization_index) {
        return Err(PurchaseError::NoCarSlot);
    }
    parts.set_preset(car.handle, customization_index);
    let (career_index, car_slot) = write_car(stable, &owned, customization_index, &parts)?;
    Ok(Purchase { handle: owned.handle, car_slot, career_index, price: 0 })
}

/// A handle no car uses. Garage handles normally follow the slot number.
fn free_handle(stable: &Stable) -> Result<u32, PurchaseError> {
    let slot = stable.cars.iter().position(CarRecord::is_free).ok_or(PurchaseError::NoCarSlot)?;
    (slot as u32..u32::MAX).find(|&id| stable.car_by_handle(id).is_none()).ok_or(PurchaseError::NoCarSlot)
}

/// Writes the owned record of `car` into the first free car slot, with a fresh career record for it. Returns the career
/// record index and the car slot. Nothing is written when there is no free career record or car slot.
fn write_car(
    stable: &mut Stable,
    car: &LotCar,
    customization_index: u8,
    parts: &CustomizationRecord,
) -> Result<(u8, usize), PurchaseError> {
    if stable.car_by_handle(car.handle).is_some() {
        return Err(PurchaseError::AlreadyOwned);
    }
    let career_index = stable.careers.iter().position(CareerRecord::is_unused).ok_or(PurchaseError::NoCareerSlot)?;
    let career_index = u8::try_from(career_index).map_err(|_| PurchaseError::NoCareerSlot)?;
    let car_slot = stable.cars.iter().position(CarRecord::is_free).ok_or(PurchaseError::NoCarSlot)?;

    let record = CarRecord {
        handle: car.handle,
        frontend_key: car.frontend_key,
        vehicle_key: car.vehicle_key,
        flags: CarRecord::CLASS_MASK | CarRecord::FLAG_OWNED,
        customization_index,
        career_index,
        tail: [0; 2],
    };
    // A previous owner may have left an entire part list in the freed slot.
    let at = usize::from(customization_index) * CUSTOMIZATION_RECORD_LEN;
    let bytes = stable.customization.get_mut(at..at + CUSTOMIZATION_RECORD_LEN).ok_or(PurchaseError::NoCarSlot)?;
    bytes.copy_from_slice(parts.as_bytes());
    stable.cars[car_slot] = record;
    let career = stable.careers.get_mut(usize::from(career_index)).ok_or(PurchaseError::NoCareerSlot)?;
    *career = CareerRecord::new(career_index);
    Ok((career_index, car_slot))
}

/// The lot state of the car must be buyable at this stage (spec 1).
fn check_offer(car: &LotCar, stage: u8) -> Result<(), PurchaseError> {
    match car.state_at(stage) {
        LotState::Buyable => Ok(()),
        LotState::Locked => Err(PurchaseError::Locked),
        LotState::NotOffered => Err(PurchaseError::NotOffered),
    }
}

/// The career records in use.
fn used_career_records(stable: &Stable) -> usize {
    stable.careers.iter().filter(|record| !record.is_unused()).count()
}

//! Why the car lot refuses a purchase or a sale, in words (`docs/specs/career-car-lot.md` sections 3 and 4).

use nfsmw_career::carlot::{self, Limits, LotCar, PurchaseError, SaleError};
use nfsmw_career::settings::CareerSettings;
use nfsmw_career::stable::Stable;

use super::label;
use crate::ui::Text;

/// The notice that refuses a purchase before the question: not enough cash, or no room in the Safe House (the owned
/// cars at the limit, or no free career record). `None` when the purchase may be asked. The limits come from the caller:
/// [`Limits::for_players`] for the players sharing the career.
pub fn buy_refusal(settings: &CareerSettings, stable: &Stable, car: &LotCar, limits: &Limits) -> Option<Text> {
    if car.price > settings.cash {
        return Some(label("CAR_LOT_NO_CASH"));
    }
    let owned_full = carlot::owned_count(stable) >= limits.owned_cars;
    let no_record = stable.careers.iter().all(|record| !record.is_unused());
    if owned_full || no_record {
        return Some(label("CAR_LOT_NO_ROOM"));
    }
    if stable.cars.iter().any(|c| !c.is_free() && c.is_owned() && c.frontend_key == car.frontend_key) {
        return Some(buy_text(PurchaseError::AlreadyOwned));
    }
    None
}

/// The notice for a refused purchase (`docs/specs/career-car-lot.md` section 3).
pub(super) fn buy_text(error: PurchaseError) -> Text {
    match error {
        PurchaseError::NotEnoughCash => label("CAR_LOT_NO_CASH"),
        PurchaseError::GarageFull | PurchaseError::NoCareerSlot | PurchaseError::NoCarSlot => label("CAR_LOT_NO_ROOM"),
        PurchaseError::NotOffered => Text::key("career-car-not-for-sale"),
        PurchaseError::Locked => Text::key("career-car-not-available"),
        PurchaseError::AlreadyOwned => Text::key("career-car-already-owned"),
    }
}

/// The notice for a refused sale (`docs/specs/career-car-lot.md` section 4).
pub(super) fn sell_text(error: SaleError) -> Text {
    match error {
        SaleError::NotAllowed => Text::key("career-car-no-sale-here"),
        SaleError::NoCareerRecord | SaleError::NoPrice => Text::key("career-car-not-in-safehouse"),
        SaleError::Impounded => label("CS_NO_DELETE_IMPOUNDED_CAR"),
        SaleError::LastCar => label("CL_LAST_CAR"),
    }
}

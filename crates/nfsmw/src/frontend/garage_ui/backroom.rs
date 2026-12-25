//! The door to the shop's backroom (`docs/specs/garage-part-order.md`, "The backroom").

use nfsmw_data::car::physics::PerformanceCategory;

use crate::garage::{Model, menu_rows::Row};

/// "The N2O, Turbo and Supercharger Marker can only be used if the car is already equipped with tunable versions of these parts."
pub(super) const UNUSABLE_MARKERS: u32 = 0x003b_3e83;

/// The markers that need a part of their kind on the car, by their place in `Model::shop_marker_counts`.
const NEED_A_PART: [(usize, PerformanceCategory); 2] =
    [(4, PerformanceCategory::Induction), (3, PerformanceCategory::Nitrous)];

/// What the button for the backroom does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Door {
    Closed,
    Open,
    /// The player holds markers this car cannot use and is told so first; then the door opens when other markers are left.
    Warns {
        then_opens: bool,
    },
}

/// Whether the shop offers the backroom: the player holds a marker and stands in the front room with an ordinary car.
pub(super) fn offered(model: &Model) -> bool {
    model.shop
        && !model.backroom
        && model.selected().is_some_and(|car| !car.hero)
        && model.shop_marker_counts[1..].iter().any(|count| *count > 0)
}

pub(super) fn door(model: &Model) -> Door {
    if !offered(model) {
        return Door::Closed;
    }
    let unusable = NEED_A_PART
        .into_iter()
        .filter(|(kind, part)| model.shop_marker_counts[*kind] > 0 && !Row::Junkman(*part).enabled(model))
        .count();
    if unusable == 0 {
        return Door::Open;
    }
    let held: u32 = model.shop_marker_counts[1..].iter().sum();
    // The original counts the unusable kinds, not the markers: two of one kind open the door.
    Door::Warns { then_opens: held as usize > unusable }
}

//! The first-car pick of the car lot (`JumpToCarLot`, `docs/specs/story-flow.md` section 2.3): the owned car under the cursor
//! becomes the current car, and the drive to the first safe house starts in it (`flow_prologue.rs`).

use super::car_lot::{Key, Tab, items};
use crate::career::CareerHandle;
use crate::frontend::logic::{Cx, Footer};

pub(super) const FOOTER_GROUPS: [u32; 2] = [0xA5E3_45EF, 0xB66F_0FEC];
pub(super) const FOOTER_POS2: u32 = 0x001B_20C3;

/// The stock first-car layout moves Back off-screen and takes its place with Accept.
pub(super) fn position_footer(cx: &mut Cx) {
    for group in FOOTER_GROUPS {
        cx.script(group, FOOTER_POS2);
    }
}

/// The hints of the lot on a car that is `offered` or not. Those of a `listed_first` lot, where a look lists the hints of the
/// first car's lot, leave Back out as the package does by moving it off the screen.
pub(super) fn footer(listed_first: bool, offered: bool) -> Footer {
    match (listed_first, offered) {
        (true, offered) => Footer::FirstCar { offered },
        (false, true) => Footer::CarSelect,
        (false, false) => Footer::CarSelectLocked,
    }
}

/// Makes the owned car at `cursor` the current car. `false` when that row is not an owned car (a lot row, or no row).
pub(super) fn pick_first_car(cursor: usize) -> bool {
    CareerHandle::shared()
        .with(|career| {
            let Key::Owned(handle) = items(career, Tab::Owned).into_iter().nth(cursor)?.key else {
                return None;
            };
            career.settings.car_handle = handle;
            Some(())
        })
        .flatten()
        .is_some()
}

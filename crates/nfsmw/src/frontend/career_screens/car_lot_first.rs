//! The first-car pick of the car lot (`JumpToCarLot`, `docs/specs/story-flow.md` section 2.3): the owned car under the cursor
//! becomes the current car, and the drive to the first safe house starts in it (`flow_prologue.rs`).

use super::car_lot::{Key, Tab, items};
use crate::career::CareerHandle;
use crate::frontend::logic::{Cx, Footer};

pub(super) const FOOTER_GROUPS: [u32; 2] = [0xA5E3_45EF, 0xB66F_0FEC];
pub(super) const FOOTER_POS2: u32 = 0x001B_20C3;

/// The stock first-car layout moves Back off-screen and takes its place with Accept.
pub(super) fn open_package(cx: &mut Cx, first: bool) {
    if !first {
        cx.rt.post_to_package(cx.package, super::car_lot_look::LOT_MODE);
        return;
    }
    cx.rt.post_to_package(cx.package, 0x3A12_D2F5);
    for group in FOOTER_GROUPS {
        cx.script(group, FOOTER_POS2);
    }
}

/// The first purchase offers no way back, including in the package footer.
pub(super) fn footer(first: bool, offered: bool) -> Footer {
    match (first, offered) {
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

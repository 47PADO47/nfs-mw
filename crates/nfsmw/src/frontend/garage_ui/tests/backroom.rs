//! The door to the backroom: what it needs, and the warning for markers this car cannot use.

use blackbox_feng::runtime::pad;
use nfsmw_data::car::physics::PerformanceCategory::Nitrous;

use super::super::backroom::{Door, door};
use super::{Harness, Page, model};
use crate::garage::Model;

/// A shop's car that could take the special nitrous but has none yet, and a player with a marker for it.
fn nitrous_marker() -> Model {
    let mut model = model();
    model.shop = true;
    model.shop_marker_counts[3] = 1;
    model.cars[0].performance.categories[Nitrous as usize].junkman = true;
    model.cars[0].performance.categories[Nitrous as usize].stock_present = false;
    model.draft.performance.levels[Nitrous as usize] = 0;
    model
}

#[test]
fn a_marker_without_its_part_warns_before_the_backroom() {
    let mut model = nitrous_marker();
    assert_eq!(door(&model), Door::Warns { then_opens: false });
    model.shop_marker_counts[8] = 1;
    assert_eq!(door(&model), Door::Warns { then_opens: true });
    model.draft.performance.levels[Nitrous as usize] = 1;
    assert_eq!(door(&model), Door::Open);
    model.backroom = true;
    assert_eq!(door(&model), Door::Closed);
    model.backroom = false;
    model.shop_marker_counts.fill(0);
    assert_eq!(door(&model), Door::Closed);
}

#[test]
#[ignore = "requires installed original garage packages"]
fn installed_garage_backroom_warning_is_answered_before_the_door_opens() {
    for (body_markers, opens) in [(0, false), (1, true)] {
        let mut model = nitrous_marker();
        model.shop_marker_counts[8] = body_markers;
        let mut h = Harness::open(Page::Main, model);
        h.press(pad::BUTTON0 << 4);
        assert_eq!(h.top(), "Dialog.fng", "{body_markers} body markers");
        assert!(!h.model.backroom);
        h.press(pad::ACCEPT);
        assert_eq!(h.top(), "CustomizeMain.fng");
        assert_eq!(h.model.backroom, opens, "{body_markers} body markers");
    }
}

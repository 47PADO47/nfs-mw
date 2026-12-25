//! The car lot in the Custom look: the cars for sale and nothing else.

use blackbox_feng::runtime::pad;

use super::*;
use crate::frontend::career_screens::rep_sheets::playtest::Harness;
use crate::ui::theme::{CarCard, MenuValue};

fn card(h: &Harness) -> CarCard {
    match h.list().entries.remove(0).value {
        MenuValue::Car(card) => *card,
        other => panic!("no car: {other:?}"),
    }
}

/// A lot with the installed cars and 30,000 to spend. `owned` puts a car in the garage, as on a road visit.
fn career(owned: bool) -> Career {
    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    crate::frontend::quick_play::pool::load_now(&dir);
    let mut career = Career::new("lot", crate::career::CareerData::cached(&dir).unwrap(), &Default::default()).unwrap();
    career.settings.cash = 30_000;
    if owned {
        career.settings.stage = 15;
        let car = career.data.cars.iter().find(|car| car.name == "gti").unwrap().clone();
        career.stable.cars[0] = nfsmw_career::stable::CarRecord {
            handle: 7,
            frontend_key: car.frontend_key,
            vehicle_key: car.vehicle_key,
            flags: nfsmw_career::stable::CarRecord::CLASS_MASK | nfsmw_career::stable::CarRecord::FLAG_OWNED,
            career_index: 0,
            customization_index: 0,
            ..nfsmw_career::stable::CarRecord::free()
        };
        career.stable.careers[0] = nfsmw_career::stable::CareerRecord::new(0);
        career.settings.car_handle = 7;
    }
    career
}

#[test]
#[ignore = "requires installed car selection package and career tables"]
fn installed_custom_lot_has_the_cars_for_sale_alone() {
    let _guard = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    for (first_car, from_world) in [(true, false), (false, true), (false, false)] {
        CareerHandle::shared().set(career(!first_car));
        CareerHandle::shared().begin_play();
        let mut h = Harness::installed().custom();
        h.open(screen::CAR_SELECT, Box::new(CarLotLogic { first_car, from_world, ..CarLotLogic::new() }));
        h.press(pad::RIGHT);
        let (shown, name) = (card(&h), h.list().entries.remove(0).label);
        assert!(shown.tabs.is_empty(), "no list under the title");
        assert_eq!(shown.place, 2);
        assert!(shown.count > 1);
        for mask in [pad::UP, pad::DOWN, pad::DOWN] {
            h.press(mask);
            assert_eq!(h.list().entries.remove(0).label, name, "up and down keep the car");
            assert_eq!(card(&h).count, shown.count, "and the list");
        }
        CareerHandle::shared().clear();
    }
}

use std::sync::Arc;

use blackbox_attrib::vlt_hash;
use nfsmw_career::blacklist::{BinDef, KIND_CASH_BONUS, KIND_PINK_SLIP};
use nfsmw_career::carlot::{LotCar, LotClass};
use nfsmw_career::economy::markers::MarkerKind;
use nfsmw_career::settings::NewCareer;
use nfsmw_career::stable::CarRecord;

use super::*;
use crate::career::CareerData;

/// A bin with no races and no rival, only its number. The Blacklist needs bins 1 to 15 once each.
fn bin(number: u8) -> BinDef {
    BinDef {
        number,
        races: Vec::new(),
        races_needed: 0,
        challenges_needed: 0,
        bounty_needed: 0,
        rival_events: Vec::new(),
    }
}

/// A car of the car lot. Its handle is the name hash, as the install's preset cars have it.
fn lot_car(name: &str) -> LotCar {
    LotCar {
        name: name.to_string(),
        handle: vlt_hash(name),
        frontend_key: 0xC0,
        vehicle_key: vlt_hash(name),
        price: 26_000,
        unlock_rank: 16,
        for_sale: true,
        class: LotClass::Europe,
    }
}

/// A career table with the 15 bins and the given car lot.
fn career(cars: Vec<LotCar>) -> Career {
    let data = CareerData {
        bins: (1..=15).map(bin).collect(),
        milestones: Vec::new(),
        traps: Vec::new(),
        cars,
        heat: Default::default(),
        ranks: Default::default(),
        gameplay: Default::default(),
        shop_awards: Vec::new(),
    };
    Career::new("mwo", Arc::new(data), &NewCareer::default()).unwrap()
}

fn cash(value: i32) -> Reward {
    Reward { kind: Some(KIND_CASH_BONUS), value, ..Reward::default() }
}

fn pink_slip(preset: &str) -> Reward {
    Reward { kind: Some(KIND_PINK_SLIP), preset: Some(preset.to_string()), ..Reward::default() }
}

fn marker(kind: u8) -> Reward {
    Reward { kind: Some(kind), ..Reward::default() }
}

fn part(number: u32) -> Reward {
    Reward { part: Some(number), ..Reward::default() }
}

fn owned_cars(career: &Career) -> usize {
    career.stable.cars.iter().filter(|car| car.counts()).count()
}

#[test]
fn cash_is_added_at_once_and_is_not_stored_as_a_marker() {
    let mut c = career(Vec::new());
    let before = c.settings.cash;
    let effects = grant_rewards(&mut c, &[cash(500)], false);
    assert_eq!(effects, [RewardEffect::CashAdded(500)]);
    assert_eq!(c.settings.cash, before + 500);
    assert_eq!(MarkerInventory::from_table(&c.settings.inventory[..]).unwrap().count_entries(0x13, 0), 0);
}

#[test]
fn an_out_of_jail_free_marker_is_stored_and_read_back_into_the_markers() {
    let mut c = career(Vec::new());
    let effects = grant_rewards(&mut c, &[marker(0x11)], false);
    assert_eq!(effects, [RewardEffect::MarkerAdded { kind: 0x11 }]);
    assert_eq!(c.markers.count(MarkerKind::JailFree), 1);
    assert_eq!(MarkerInventory::from_table(&c.settings.inventory[..]).unwrap().count(MarkerKind::JailFree), 1);
}

#[test]
fn an_impound_strike_and_an_impound_release_are_stored_as_their_kinds() {
    let mut c = career(Vec::new());
    grant_rewards(&mut c, &[marker(0x14), marker(0x15)], false);
    assert_eq!(c.markers.count(MarkerKind::ExtraStrike), 1);
    assert_eq!(c.markers.count(MarkerKind::ImpoundRelease), 1);
}

#[test]
fn a_part_unlock_is_stored_with_its_part_number_as_the_type() {
    let mut c = career(Vec::new());
    let effects = grant_rewards(&mut c, &[part(8)], false);
    assert_eq!(effects, [RewardEffect::PartUnlocked { part: 8 }]);
    assert_eq!(MarkerInventory::from_table(&c.settings.inventory[..]).unwrap().count_entries(8, 0), 1);
}

#[test]
fn a_pink_slip_adds_the_preset_car_to_the_stable_once() {
    let mut c = career(vec![lot_car("BL05")]);
    let effects = grant_rewards(&mut c, &[pink_slip("BL05")], false);
    assert_eq!(effects, [RewardEffect::AddCar { preset: "BL05".to_string() }]);
    let car = c.stable.car_by_handle(vlt_hash("BL05")).copied().expect("the preset car is in the stable");
    assert_eq!(car.flags, CarRecord::CLASS_MASK | CarRecord::FLAG_OWNED);
    assert_eq!(owned_cars(&c), 1);

    let again = grant_rewards(&mut c, &[pink_slip("BL05")], false);
    assert_eq!(again, [RewardEffect::CarAlreadyOwned { preset: "BL05".to_string() }]);
    assert_eq!(owned_cars(&c), 1, "a second pink slip for the same car adds nothing");
}

#[test]
fn a_pink_slip_for_a_car_the_car_lot_does_not_list_adds_no_car() {
    let mut c = career(Vec::new());
    let effects = grant_rewards(&mut c, &[pink_slip("BL05")], false);
    assert_eq!(effects, [RewardEffect::CarUnavailable { preset: "BL05".to_string() }]);
    assert_eq!(owned_cars(&c), 0);
}

#[test]
fn deferred_rewards_are_queued_and_neither_paid_nor_stored() {
    let mut c = career(vec![lot_car("BL05")]);
    let before = c.settings.cash;
    let effects = grant_rewards(&mut c, &[cash(300), pink_slip("BL05"), marker(0x11)], true);
    assert_eq!(effects.len(), 3);
    assert!(effects.iter().all(|effect| matches!(effect, RewardEffect::Queued(_))));
    assert_eq!(c.popups.entries().len(), 3);
    assert_eq!(c.settings.cash, before);
    assert_eq!(owned_cars(&c), 0);
    assert_eq!(c.markers.count(MarkerKind::JailFree), 0);
}

#[test]
#[ignore = "requires installed car and rival databases"]
fn installed_pink_slips_resolve_the_awarded_preset_after_reload() {
    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let data = CareerData::cached(&dir).unwrap();
    let tables = nfsmw_data::car::CarTables::load(&dir).unwrap();
    for rank in 2..=15 {
        let mut c = Career::new("award", data.clone(), &NewCareer::default()).unwrap();
        let name = format!("BL{rank}");
        grant_rewards(&mut c, &[pink_slip(&name)], false);
        let bytes = c.profile_bytes();
        let back = Career::from_profile_bytes("award", &bytes, data.clone()).unwrap();
        let handle = blackbox_hash::bstring_hash(&name);
        let car = back.stable.car_by_handle(handle).unwrap_or_else(|| panic!("missing {name}"));
        let preset = tables.preset(&name).unwrap();
        assert_eq!(car.vehicle_key, preset.vehicle_key as u32, "{name}");
        assert_eq!(owned_cars(&back), 1);
    }
}

#[test]
fn a_bonus_template_is_copied_once_and_keeps_its_parts_after_reload() {
    let car = lot_car("BL15");
    let mut c = career(vec![car.clone()]);
    let template = CarRecord {
        handle: car.handle,
        frontend_key: car.frontend_key,
        vehicle_key: car.vehicle_key,
        flags: CarRecord::CLASS_MASK | 8,
        customization_index: 6,
        ..CarRecord::free()
    };
    c.stable.cars[0] = template;
    let mut parts = nfsmw_career::stable::CustomizationRecord::default();
    parts.set_part(4, Some(122));
    assert!(c.stable.set_customization_for_handle(car.handle, &parts));
    let before = (c.settings.car_handle, c.settings.cash);
    assert_eq!(
        grant_rewards(&mut c, &[pink_slip("BL15")], false),
        [RewardEffect::AddCar { preset: "BL15".to_string() }]
    );
    let mut back = Career::from_profile_bytes("won", &c.profile_bytes(), c.data.clone()).unwrap();
    assert_eq!((back.settings.car_handle, back.settings.cash), before);
    assert_eq!(back.stable.cars[0], template);
    assert_eq!(back.stable.customization_for_handle(car.handle), Some(parts));
    let won = back.stable.cars.iter().find(|r| r.counts()).unwrap();
    assert_ne!(won.handle, car.handle);
    let copy = back.stable.customization_for_handle(won.handle).unwrap();
    assert_eq!(copy.part(4), Some(122));
    assert_eq!(copy.preset_handle(), car.handle);
    assert_eq!(copy.as_bytes()[404], won.customization_index);
    assert_eq!(
        grant_rewards(&mut back, &[pink_slip("BL15")], false),
        [RewardEffect::CarAlreadyOwned { preset: "BL15".to_string() }]
    );
    assert_eq!(owned_cars(&back), 1);
}

#[test]
fn the_final_pursuit_awards_the_garage_copy_once_and_respects_the_next_car_choice() {
    use nfsmw_career::settings::Flags;
    let car = lot_car(FINAL_PRESET);
    let mut c = career(vec![car.clone()]);
    let template = CarRecord {
        handle: car.handle,
        frontend_key: car.frontend_key,
        vehicle_key: car.vehicle_key,
        flags: CarRecord::CLASS_MASK | 8,
        customization_index: 6,
        ..CarRecord::free()
    };
    c.stable.cars[0] = template;
    let previous = c.settings.car_handle;
    let money = c.cash();
    let levels = [1, 2, 1, 0, 0, 1, 2];
    let handle = award_final_car(&mut c, levels).unwrap();
    assert_ne!(handle, car.handle);
    let mut back = Career::from_profile_bytes("won", &c.profile_bytes(), c.data.clone()).unwrap();
    assert_eq!(back.stable.cars[0], template);
    assert_eq!(back.settings.car_handle, handle);
    assert_eq!(back.stable.owned_preset_handle(car.handle), Some(handle));
    assert!(back.settings.flags.contains(Flags::E3_CAR_GIVEN));
    assert_eq!(back.stable.customization_for_handle(handle).unwrap().performance(), levels.map(i32::from));
    assert_eq!(back.cash(), money);
    back.settings.car_handle = previous;
    assert_eq!(award_final_car(&mut back, [0; 7]), None);
    assert_eq!(back.settings.car_handle, previous);
    assert_eq!(owned_cars(&back), 1);
}

#[test]
fn unavailable_final_preset_keeps_the_existing_car_and_the_award_pending() {
    let mut c = career(vec![]);
    let before = (c.settings.car_handle, c.settings.flags, c.cash());
    assert_eq!(award_final_car(&mut c, [0; 7]), None);
    assert_eq!((c.settings.car_handle, c.settings.flags, c.cash()), before);
    assert_eq!(owned_cars(&c), 0);
}

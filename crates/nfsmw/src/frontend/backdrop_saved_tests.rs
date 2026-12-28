//! A saved car is one car everywhere: the custom race's car select, its bars and the race build what the career saved.

use super::*;
use crate::app::test_backend::NullBackend;
use crate::career::{Career, CareerData, CareerHandle, SHARED_CAREER_TEST};
use crate::frontend::custom_race::car_list::{Entry, List, entries};
use crate::frontend::custom_race::car_select::progress;
use crate::frontend::custom_race::start::wear_saved_car;
use crate::frontend::look::CarLook;
use crate::frontend::quick_play::pool::{self, CarPool};
use crate::scenes::world::{DriveOptions, Options, WorldScene};
use crate::viewer::Scene;
use nfsmw_career::stable::{CarRecord, CustomizationRecord};
use nfsmw_data::car::customization::Category;

const LEVELS: [i32; 7] = [2, 1, 2, 1, 3, 2, 1];

fn install() -> GameDir {
    GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("select an install")).unwrap()
}

/// A record with a body kit, a paint and upgrades of its own.
fn customized(dir: &GameDir) -> CustomizationRecord {
    let model = catalog(dir, "COBALTSS").unwrap();
    let parts = model.cars[0].parts.as_ref().unwrap();
    let tables = CarTables::load(dir).unwrap();
    let mut record = CustomizationRecord::default();
    for category in [Category::Body, Category::Paint] {
        let stock = parts.stock[category as usize];
        let choice = parts.choices[category as usize].iter().find(|choice| Some(choice.hash) != stock).unwrap();
        let index = tables.parts.parts().iter().position(|part| part.name_hash == choice.hash).unwrap();
        assert!(record.set_part(category.slot(), Some(index.try_into().unwrap())));
    }
    record.set_performance(LEVELS, 1 << 4);
    record
}

fn own(career: &mut Career, slot: usize, handle: u32, flags: u32, record: &CustomizationRecord) {
    let key = blackbox_attrib::vlt_hash("cobaltss");
    career.stable.cars[slot] = CarRecord {
        handle,
        frontend_key: key,
        vehicle_key: key,
        flags: flags | CarRecord::CLASS_MASK,
        customization_index: slot as u8,
        career_index: slot as u8,
        tail: [0; 2],
    };
    career.stable.set_customization_for_handle(handle, record);
}

fn world(dir: &GameDir, renderer: &mut NullBackend, car: &str) -> WorldScene {
    let drive = Some(DriveOptions { car: car.to_owned(), script: None });
    let options =
        Options { at: None, height: 30.0, heading: 0.0, pitch: 0.0, fog_distance: 1000.0, wait_for_load: false, drive };
    let mut scene = WorldScene::open(dir, options).unwrap();
    scene.init(renderer).unwrap();
    scene
}

fn solids(car: &CarModel) -> Vec<u32> {
    let mut keys: Vec<_> = car.placements.iter().map(|placement| placement.solid).collect();
    keys.sort_unstable();
    keys
}

/// The preview, the Showcase, the bars and the race of `entry` against what was saved for it.
fn same_car_everywhere(dir: &GameDir, pool: &CarPool, entry: &Entry, record: &CustomizationRecord) {
    let model = catalog(dir, "COBALTSS").unwrap();
    let saved =
        crate::scenes::world::career_preview_selection(dir, &model, "COBALTSS", "SAVED", 0, record, None).unwrap();
    assert!(!saved.parts.is_stock());
    assert_eq!(saved.performance.levels.map(i32::from), LEVELS);
    let options = LoadOptions { lod: 'A', all_parts: false, preset: None };
    let expected = nfsmw_data::car::load_customized(dir, "COBALTSS", &options, &saved.parts).unwrap();
    for look in [Look::Car(entry.look.clone()), Look::Showcase(entry.look.clone())] {
        let (shown, _) = load(dir, &look).expect("a saved car").unwrap();
        assert_eq!(solids(&shown), solids(&expected));
        assert_eq!(shown.paint.as_ref().map(|p| p.rgb), expected.paint.as_ref().map(|p| p.rgb));
    }
    assert_eq!(entry.package, saved.performance, "the bars");
    let rate = |package| pool.ratings_of(&entry.car).unwrap().rating(package);
    assert_ne!(rate(entry.package), rate(Default::default()));

    let mut renderer = NullBackend::new(crate::settings::test_caps::native());
    let mut scene = world(dir, &mut renderer, &entry.car.folder);
    wear_saved_car(dir, &mut scene, &mut renderer, entry.custom.as_deref().unwrap()).unwrap();
    let driven = scene.garage().unwrap();
    assert_eq!(driven.applied.parts, saved.parts, "the race");
    assert_eq!(driven.applied.performance, saved.performance);
    assert_eq!(driven.applied.color, saved.color);
    let mine = entry.custom.as_deref().filter(|id| !crate::garage::my_cars::is_career(id));
    assert_eq!(driven.custom_slot.as_deref(), mine, "a career car is not saved into My Cars");
}

#[test]
#[ignore = "requires the installed game"]
fn installed_career_and_my_cars_are_the_saved_cars_in_the_car_select_and_the_race() {
    let _career = SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let dir = install();
    let pool = pool::load_now(&dir);
    let record = customized(&dir);
    let data = CareerData::cached(&dir).unwrap();
    let mut career = Career::new("SAVED", data, &Default::default()).unwrap();
    own(&mut career, 0, 42, CarRecord::FLAG_OWNED, &record);
    own(&mut career, 1, 43, CarRecord::FLAG_OWNED, &CustomizationRecord::default());
    own(&mut career, 2, 44, CarRecord::FLAG_QUICK_RACE, &record);
    CareerHandle::shared().load(career);

    let progress = progress();
    let cobalt = |entry: &&Entry| entry.car.folder == "COBALTSS";
    let owned = entries(List::Career, &pool, &progress);
    let owned: Vec<_> = owned.iter().filter(cobalt).collect();
    assert_eq!(owned.len(), 2, "two cars of one model");
    same_car_everywhere(&dir, &pool, owned[0], &record);
    let (stock, _) = load(&dir, &Look::Car(owned[1].look.clone())).unwrap().unwrap();
    let (shown, _) = load(&dir, &Look::Car(owned[0].look.clone())).unwrap().unwrap();
    assert_ne!(solids(&stock), solids(&shown), "each car keeps its own setup");
    let mine = entries(List::MyCars, &pool, &progress);
    let mine = mine.iter().find(|entry| entry.custom.as_deref() == Some("native-0000002c")).expect("the imported car");
    same_car_everywhere(&dir, &pool, mine, &record);

    // A setup stored by this build: the look carries it, and a changed one is another look.
    let model = catalog(&dir, "COBALTSS").unwrap();
    let saved =
        crate::scenes::world::career_preview_selection(&dir, &model, "COBALTSS", "SAVED", 0, &record, None).unwrap();
    let setup = crate::garage::presets::encode(&saved).unwrap();
    let look = CarLook::my_car("COBALTSS", "slot-1", &setup);
    let (stored, _) = load(&dir, &Look::Car(look.clone())).unwrap().unwrap();
    assert_eq!(solids(&stored), solids(&shown));
    assert_ne!(look, CarLook::my_car("COBALTSS", "slot-1", "other"));
    CareerHandle::shared().clear();
}

#[test]
#[ignore = "requires the installed game"]
fn installed_bonus_cars_race_with_the_upgrades_their_bars_show() {
    let _career = SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    CareerHandle::shared().clear();
    let dir = install();
    let pool = pool::load_now(&dir);
    let bonus = entries(List::Bonus, &pool, &progress());
    // What the original's own saves hold for these presets.
    let levels = |name: &str| bonus.iter().find(|entry| entry.key.eq_ignore_ascii_case(name)).unwrap().package.levels;
    assert_eq!(levels("BL14"), [0, 1, 0, 1, 1, 0, 1]);
    assert_eq!(levels("BL3"), [2, 3, 2, 3, 2, 1, 3]);
    for name in ["BL14", "BL3"] {
        let entry = bonus.iter().find(|entry| entry.key.eq_ignore_ascii_case(name)).unwrap();
        let mut renderer = NullBackend::new(crate::settings::test_caps::native());
        let scene = world(&dir, &mut renderer, &format!("{}:{name}", entry.car.folder));
        assert_eq!(scene.lead_performance(), Some(entry.package), "{name}");
    }
}

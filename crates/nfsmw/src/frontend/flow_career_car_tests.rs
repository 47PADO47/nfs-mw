use super::*;
use crate::career::{Career, CareerData, CareerHandle};
use crate::frontend::flow_movie_tests::install_rig;
use crate::frontend::ids::screen;
use nfsmw_career::stable::{CarRecord, CareerRecord};
use std::sync::Arc;

#[test]
#[ignore = "requires installed safe-house/car-select packages; set NFSMW_GAME_DIR"]
fn career_batch13_safe_house_my_cars_keeps_the_selected_backdrop_live() {
    let _guard = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let mut rig = install_rig().expect("installed menu fixture");
    let data = CareerData::load(&rig.fe.dir).unwrap();
    let key = data.cars.iter().find(|car| car.name.eq_ignore_ascii_case("tt")).unwrap().clone();
    let mut career = Career::new("UI13", Arc::new(data), &Default::default()).unwrap();
    career.stable.cars[0] = CarRecord {
        handle: 7,
        frontend_key: key.frontend_key,
        vehicle_key: key.vehicle_key,
        flags: CarRecord::CLASS_MASK | CarRecord::FLAG_OWNED,
        career_index: 0,
        ..CarRecord::free()
    };
    career.stable.careers[0] = CareerRecord::new(0);
    career.settings.car_handle = 7;
    rig.fe.career = CareerHandle::shared();
    rig.fe.career.set(career);
    rig.fe.career.begin_play();
    rig.fe.save = false;
    rig.with(|fe, host, env| {
        fe.open_safe_house(host, env);
        assert_eq!(fe.screens.top(), Some(screen::MAIN_MENU_SUB));
        fe.apply(vec![Command::CareerCar(CarSelectAction::Open(CarSelectEntry::Plain))], host, env);
        assert_eq!(fe.screens.top(), Some(CAR_SELECT));
        assert_eq!(fe.stage, Stage::Menus, "the owned-car preview must continue updating");
        assert!(fe.menu_in_window);
        assert!(fe.career.is_prelude(), "Resume must build the selected car, not resume a menu scene");
        let Some(Look::SafeHouse(car)) = fe.screens.look() else { panic!("selected owned-car look") };
        assert_eq!(car.record.unwrap().handle, 7);
        assert_eq!(fe.look, fe.screens.look().unwrap());
        assert_eq!(fe.screens.pose(), Some("career_car_select"));
    });
    CareerHandle::shared().clear();
}

#[test]
#[ignore = "requires installed menu packages and career tables; set NFSMW_GAME_DIR"]
fn the_underground_2_bonus_is_paid_and_shown_once_before_the_career_goes_on() {
    let _guard = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let mut rig = install_rig().expect("installed menu fixture");
    let data = CareerData::load(&rig.fe.dir).unwrap();
    rig.fe.career = CareerHandle::shared();
    rig.fe.career.set(Career::new("UG2", Arc::new(data), &Default::default()).unwrap());
    rig.fe.save = false;
    rig.with(|fe, host, env| {
        let cash = |fe: &Frontend| fe.career.with_loaded(|career| career.cash());
        env.settings.ug2_bonus = true;
        fe.resume_career(host, env);
        assert_eq!(fe.screens.top(), Some(screen::DIALOG), "the notice comes first");
        assert_eq!(cash(fe), Some(10_000));
        assert_eq!(fe.stage, Stage::Menus, "the prologue waits for it");
        fe.apply(vec![Command::Pop, Command::ResumeCareer], host, env);
        assert_eq!(cash(fe), Some(10_000), "paid once");
        assert_ne!(fe.screens.top(), Some(screen::DIALOG));
        assert_eq!(fe.quick_race.as_deref(), Some("16.1.0"), "the prologue starts");
    });
    CareerHandle::shared().clear();
}

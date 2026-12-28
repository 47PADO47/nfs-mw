//! Drive the actual widgets with pointer events, rather than setting the draft directly.

use super::{Car, Category, Model, Selection, show};
use crate::devtools::kit::driver;
use crate::settings::{Partial, Settings};

struct Ui {
    ctx: egui::Context,
    model: Model,
    settings: Settings,
}

fn fixture(cars: Vec<Car>, active: &str) -> Ui {
    let selection = Selection { car: active.into(), color: None, ..Default::default() };
    Ui {
        ctx: egui::Context::default(),
        model: Model { cars, applied: selection.clone(), draft: selection, ..Model::default() },
        settings: Settings::from(Partial::default()),
    }
}

fn car(name: &str) -> Car {
    Car { folder: name.to_uppercase(), name: name.into(), paintable: true, ..Car::default() }
}

impl Ui {
    /// Run `act` on the panel and hand back the request it made. More than one is a car that loads twice.
    fn drive(&mut self, act: impl FnOnce(driver::Pass<'_>)) -> Option<Selection> {
        let mut requests = Vec::new();
        let (ctx, model, settings) = (&self.ctx, &mut self.model, &mut self.settings);
        act(&mut |events| driver::pass(ctx, events, |ctx| requests.extend(show(ctx, model, settings))));
        assert!(requests.len() <= 1, "one change, one request");
        requests.pop()
    }

    fn click(&mut self, label: &str) -> Option<Selection> {
        self.drive(|pass| driver::click(pass, label))
    }

    fn idle(&mut self) -> Option<Selection> {
        self.drive(|pass| drop(pass(Vec::new())))
    }
}

#[test]
fn the_police_cars_have_a_page_of_their_own() {
    let patrol = Car { category: Category::Police, ..car("Patrol") };
    let mut ui = fixture(vec![car("Racer"), patrol], "RACER");
    assert!(ui.click("Police").is_none());
    assert_eq!(ui.model.category, Category::Police);
    assert_eq!(ui.click("Patrol").unwrap().car, "PATROL");
    assert!(ui.click("Racing").is_none());
    assert_eq!(ui.model.category, Category::Racing);
}

#[test]
fn choosing_a_car_asks_for_it_once() {
    let mut ui = fixture(vec![car("One"), car("Two")], "ONE");
    let request = ui.click("Two").unwrap();
    assert_eq!(request.car, "TWO");
    assert_eq!(ui.model.applied.car, "ONE", "the scene owns what is applied");
    assert!(ui.idle().is_none(), "unchanged frames must not reload a car");
    ui.model.applied = request;
    assert!(ui.click("Two").is_none(), "the car that is driven changes nothing");
}

#[test]
fn the_exhaust_page_changes_the_flame_and_not_the_car() {
    let mut ui = fixture(vec![car("Racer")], "RACER");
    ui.settings.enhanced_exhaust = true;
    assert!(ui.click("Exhaust").is_none());
    let request = ui.drive(|pass| driver::choose(pass, "Flame look", "Aggressive")).expect("it applies at once");
    assert_eq!(request.car, "RACER");
    assert_eq!(request.exhaust, super::ExhaustSelection::aggressive());
    ui.model.applied = request;
    let request = ui.drive(|pass| driver::choose(pass, "Flame type", "Street race")).expect("the other type too");
    assert_eq!(ui.settings.exhaust_style.kind, crate::settings::FlameKind::Fireball);
    ui.model.applied = request;
    let request = ui.drive(|pass| driver::choose(pass, "Flame colours", "Purple haze")).expect("and its colours");
    assert_eq!(request.exhaust.street.colours(), crate::settings::StreetFlame::COLOURS[1].1);
    ui.model.applied = request;
    let back = ui.drive(|pass| driver::choose(pass, "Flame type", "Jet")).expect("and so does the way back");
    assert_eq!(back.exhaust.style().length, super::ExhaustSelection::aggressive().length, "each keeps its own values");
    assert_eq!(back.exhaust.street.colours(), crate::settings::StreetFlame::COLOURS[1].1);
}

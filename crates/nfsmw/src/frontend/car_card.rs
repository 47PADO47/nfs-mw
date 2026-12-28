//! The page of a car select for a look that lays the screen out itself (`MenuStyle::Showroom`, `ListScreen::Cars`): one
//! entry with the shown car's card. The four screens on `Car_Select.fng` (the career's car select, the car lot, the
//! custom race's car select and the garage's Add Car) fill it from what they know of the car.

use super::logic::Pick;
use super::quick_play::pool::PoolCar;
use super::quick_play::text;
use crate::ui::theme::custom::menu::showroom::{AFTER, BEFORE};
use crate::ui::theme::custom::menu::tabs::FIRST_TAB;
use crate::ui::theme::{CarCard, CarFact, DEFAULT_ASPECT, MenuEntry, MenuList, MenuStyle, MenuValue};

/// The page `title` on the car `name`.
pub(super) fn page(title: String, name: String, card: CarCard) -> MenuList {
    MenuList {
        title,
        message: String::new(),
        entries: vec![MenuEntry { value: MenuValue::Car(Box::new(card)), ..MenuEntry::plain(name, true) }],
        selected: 0,
        first: 0,
        hints: Vec::new(),
        style: MenuStyle::Showroom,
        nudge: None,
        scroll: 0.0,
        aspect: DEFAULT_ASPECT,
    }
}

/// The car alone with the orbit controls. The name and maker use the same labels as the selector.
pub(super) fn showcase((name, maker): (String, String)) -> MenuList {
    let title = match name.split_at_checked(maker.len()) {
        Some((brand, model))
            if !maker.is_empty()
                && brand.eq_ignore_ascii_case(&maker)
                && model.starts_with(char::is_whitespace)
                && !model.trim().is_empty() =>
        {
            model.trim_start().to_owned()
        }
        _ => name,
    };
    MenuList {
        title,
        message: maker,
        entries: Vec::new(),
        selected: 0,
        first: 0,
        hints: Vec::new(),
        style: MenuStyle::Showcase,
        nudge: None,
        scroll: 0.0,
        aspect: DEFAULT_ASPECT,
    }
}

/// The written name of a car of the pool and of its maker.
pub(super) fn names(car: &PoolCar) -> (String, String) {
    let maker = car.manufacturer.and_then(text::manufacturer).unwrap_or_default();
    crate::car_names::display(&car.folder, maker, &[], &crate::i18n::game)
}

/// The written name of a car of which only the front-end collection's name is known (`911turbo`), and of its maker: the
/// one whose cars include it.
pub(super) fn names_of_collection(name: &str) -> (String, String) {
    collection_names(name, &crate::i18n::game)
}

fn collection_names(name: &str, label_text: &dyn Fn(u32) -> Option<String>) -> (String, String) {
    crate::car_names::display(&name.replace('_', ""), "", &text::manufacturers(), label_text)
}

/// A fact that stands in nobody's way.
pub(super) fn fact(name: String, value: String) -> CarFact {
    CarFact { name, value, short: false }
}

/// What the pointer asks a car select for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    /// The next car (`true`) or the one before.
    Step(bool),
    /// The list with this index.
    List(usize),
}

/// What `pick` on the part `row` of the showroom does. The pointer passing over a part does nothing: it would change the car
/// on its way to somewhere else.
pub(super) fn press(row: usize, pick: Pick) -> Option<Press> {
    if pick == Pick::Hover {
        return None;
    }
    match row {
        BEFORE => Some(Press::Step(false)),
        AFTER => Some(Press::Step(true)),
        row => Some(Press::List(row - FIRST_TAB)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::logic::Way;

    #[test]
    fn showcase_splits_an_included_brand_once() {
        for (name, maker, model) in [
            ("Lexus IS300", "LEXUS", "IS300"),
            ("IS300", "LEXUS", "IS300"),
            ("BMW", "BMW", "BMW"),
            ("BMW325", "BMW", "BMW325"),
            ("911 Turbo", "", "911 Turbo"),
        ] {
            let card = showcase((name.into(), maker.into()));
            assert_eq!(card.title, model);
            assert_eq!(card.message, maker);
        }
    }

    #[test]
    fn a_press_steps_or_opens_a_list_and_passing_over_does_nothing() {
        let pressed = |row| press(row, Pick::Press(Way::Stay, 0.0));
        assert_eq!(pressed(BEFORE), Some(Press::Step(false)));
        assert_eq!(pressed(AFTER), Some(Press::Step(true)));
        assert_eq!(pressed(FIRST_TAB + 3), Some(Press::List(3)));
        assert_eq!(press(AFTER, Pick::Hover), None);
    }

    #[test]
    fn a_car_is_named_as_the_language_writes_it_and_an_unknown_maker_is_left_out() {
        let car = PoolCar {
            name: "carreragt".into(),
            folder: "CARRERAGT".into(),
            rank: 0,
            handle: 1,
            manufacturer: Some(4),
            stats: None,
        };
        assert_eq!(names(&car), ("Carrera GT".to_owned(), "Porsche".to_owned()));
        assert_eq!(names(&PoolCar { manufacturer: None, ..car }).1, "");
    }

    #[test]
    fn a_collection_is_named_by_the_maker_that_has_the_car() {
        let label =
            |hash| (hash == blackbox_text::label_hash("CARNAME_PORSCHE_911TURBO")).then(|| "911 Turbo".to_owned());
        assert_eq!(collection_names("911turbo", &label), ("911 Turbo".to_owned(), "Porsche".to_owned()));
        assert_eq!(collection_names("carrera_gt", &label).0, "Carrera GT");
    }
}

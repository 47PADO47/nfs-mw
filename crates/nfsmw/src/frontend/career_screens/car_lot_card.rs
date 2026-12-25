//! The car lot's page for a look that lays the car select out itself (`car_card.rs`).

use super::car_lot::{Item, Key, Tab, items};
use super::car_lot_look::{lock_sentence, pool_car, shown_ratings};
use crate::career::Career;
use crate::frontend::car_card::{fact, names, page};
use crate::hud::game_word;
use crate::i18n::fmt::grouped;
use crate::i18n::t;
use crate::ui::theme::{CarCard, CarFact, CarRival, MenuList};

/// The language's words for the lot, the price and the cash.
const LOT_TITLE: u32 = 0xB9D7_1959;
const PRICE: u32 = 0x7D5A_BBC0;
const CASH: u32 = 0x073B_79E0;

/// How the lot stands: the list that is open, the car shown, whether the other list can be opened, and whether the player
/// has a car to compare with.
#[derive(Clone, Copy, Debug)]
pub(super) struct Place {
    pub tab: Tab,
    pub cursor: usize,
    pub lists: bool,
    pub first_car: bool,
}

/// The lot's page.
pub(super) fn lot_page(career: &Career, place: Place) -> MenuList {
    let rows = items(career, place.tab);
    let title = game_word(LOT_TITLE, "Car Lot");
    let tabs = match place.lists {
        true => vec![title.clone(), t!("car-select-owned")],
        false => Vec::new(),
    };
    let tab = match place.tab {
        Tab::Lot => 0,
        Tab::Owned => 1,
    };
    let Some(row) = rows.get(place.cursor) else {
        return page(title, String::new(), CarCard { tabs, tab, ..CarCard::default() });
    };
    let (name, maker) = pool_car(&row.name).map(|(car, _)| names(&car)).unwrap_or_default();
    let cash = career.settings.cash;
    let price = match place.tab {
        Tab::Lot => {
            CarFact { name: game_word(PRICE, "Cost"), value: grouped(i64::from(row.price)), short: row.price > cash }
        }
        Tab::Owned => fact(t!("car-select-sale"), grouped(i64::from(row.price))),
    };
    let measured = place.tab == Tab::Lot && !place.first_car;
    let card = CarCard {
        maker,
        place: place.cursor + 1,
        count: rows.len(),
        ratings: shown_ratings(career, Some(row)),
        against: measured.then(|| own_car(career)).flatten(),
        facts: vec![price, fact(game_word(CASH, "Cash"), grouped(i64::from(cash)))],
        locked: row.locked.then(|| lock_sentence(row).unwrap_or_default()),
        tabs,
        tab,
        ..CarCard::default()
    };
    page(title, name, card)
}

/// The car the player drives now, which a car for sale is measured against.
fn own_car(career: &Career) -> Option<CarRival> {
    let current = Key::Owned(career.settings.car_handle);
    let row: Item = items(career, Tab::Owned).into_iter().find(|item| item.key == current)?;
    let (car, _) = pool_car(&row.name)?;
    Some(CarRival { name: names(&car).0, ratings: shown_ratings(career, Some(&row))? })
}

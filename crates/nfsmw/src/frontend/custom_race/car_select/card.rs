//! The custom race's car select for a look that lays the screen out itself (`frontend/car_card.rs`): the lists under each
//! other, and the shown car's card. A rival's car says whose it is.

use blackbox_text::label_hash;

use super::{CarSelect, Entry, List, NO_CARS, NO_MY_CARS};
use crate::frontend::car_card::{Press, fact, names, page, press};
use crate::frontend::career_screens::car_lot::ratings;
use crate::frontend::logic::{Cx, Pick};
use crate::frontend::quick_play::text::{self, Unlock};
use crate::i18n::{game, t};
use crate::ui::Text;
use crate::ui::theme::{CarCard, CarFact, MenuList};

/// `Player 1` and `Player 2`.
const PLAYERS: [u32; 2] = [0x7B07_0984, 0x7B07_0985];

impl CarSelect {
    /// The page of the shown car. A screen whose cars are still being read has no car and says nothing about it.
    pub(super) fn page(&self) -> MenuList {
        let title = match self.is_split() {
            true => game(PLAYERS[self.player]),
            false => None,
        };
        let title = title.unwrap_or_else(|| t!("car-select-title"));
        let tabs: Vec<String> = List::ALL.iter().map(|list| game(list.label()).unwrap_or_default()).collect();
        let empty = CarCard { tabs, tab: self.list.index(), ..CarCard::default() };
        let Some(pool) = &self.pool else { return page(title, String::new(), empty) };
        let Some(entry) = self.entry() else {
            let label = match self.list {
                List::MyCars => NO_MY_CARS,
                _ => NO_CARS,
            };
            return MenuList { message: game(label).unwrap_or_default(), ..page(title, String::new(), empty) };
        };
        let (name, maker) = names(&entry.car);
        let mut facts = Vec::new();
        if let Some(times) = &self.trial {
            facts.push(fact(t!("trial-track-best"), times.track_text(&entry.car.folder)));
            facts.push(fact(t!("trial-car-best"), times.car_text()));
        }
        facts.extend(owner(entry));
        let card = CarCard {
            maker,
            place: self.at + 1,
            count: self.entries.len(),
            ratings: ratings(pool, &entry.car, entry.package),
            facts,
            locked: entry.locked.then(|| unlock_sentence(entry).unwrap_or_default()),
            ..empty
        };
        page(title, name, card)
    }

    /// A press on an arrow or on a list.
    pub(super) fn press_part(&mut self, cx: &mut Cx, row: usize, pick: Pick) {
        if self.leaving.is_some() {
            return;
        }
        match press(row, pick) {
            Some(Press::Step(true)) => self.step_car(cx, 1),
            Some(Press::Step(false)) => self.step_car(cx, -1),
            Some(Press::List(index)) if index != self.list.index() => self.open_list(cx, List::from_index(index), 0),
            Some(Press::List(_)) | None => {}
        }
    }
}

/// Whose car a preset of a rival is (`BL2` to `BL15`).
fn owner(entry: &Entry) -> Option<CarFact> {
    let member: u8 = entry.preset.as_deref()?.to_ascii_uppercase().strip_prefix("BL")?.parse().ok()?;
    let alias = game(label_hash(&text::alias_key(member)))?;
    Some(fact(t!("car-select-rival", rank = u32::from(member)), alias))
}

/// What opens a locked car. `None` when the language table has no words for it.
pub(super) fn unlock_sentence(entry: &Entry) -> Option<String> {
    match entry.unlock {
        Unlock::None => None,
        Unlock::Label(label) => Text::Game(label).resolve(),
        Unlock::Rival(member) => {
            let template = Text::Game(text::RIVAL_LABEL).resolve()?;
            let alias = Text::Game(label_hash(&text::alias_key(member))).resolve()?;
            Some(text::fill_sentence(&template, &alias, member))
        }
    }
}

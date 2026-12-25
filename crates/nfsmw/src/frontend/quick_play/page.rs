//! The brief for a look that lays the screen out itself (`MenuStyle::Showroom`, `ListScreen::Brief`): the picked car as a
//! car select shows one, with the race beside it.

use super::fill::{race_words, unlock_sentence};
use super::pool::{CarPool, PoolCar};
use super::text;
use crate::frontend::car_card;
use crate::frontend::career_screens::car_lot::ratings;
use crate::frontend::quick_race::Track;
use crate::i18n::game;
use crate::settings::SpeedUnits;
use crate::ui::theme::{CarCard, CarRace, MenuIcon, MenuList};

/// The package's title and its captions of the length, the laps and the opponents.
const TITLE: u32 = 0xBA45_8180;
const LENGTH: u32 = 0xDAE0_B2CB;
const LAPS: u32 = 0x9E8C_1179;
const OPPONENTS: u32 = 0x60A5_416F;

/// The page while the cars and the races are still being read.
pub(super) fn empty() -> MenuList {
    car_card::page(game(TITLE).unwrap_or_default(), String::new(), CarCard::default())
}

/// The page of `car` and `track`, the pick number `draw` since the screen opened.
pub(super) fn of(car: &PoolCar, track: &Track, pool: &CarPool, stage: u8, units: SpeedUnits, draw: usize) -> MenuList {
    let (name, maker) = car_card::names(car);
    let words = race_words(track, units);
    let fact = |label: u32, value: String| car_card::fact(game(label).unwrap_or_default(), value);
    let race = CarRace {
        icon: MenuIcon { texture: text::mode_icon(track.race_type), uv: [0.0, 0.0, 1.0, 1.0] },
        kind: words.kind,
        track: words.name,
        facts: vec![fact(LENGTH, words.length), fact(LAPS, words.laps), fact(OPPONENTS, words.opponents)],
    };
    let card = CarCard {
        maker,
        place: draw,
        count: 1,
        ratings: ratings(pool, car, Default::default()),
        locked: unlock_sentence(text::unlock_of(car, stage)),
        race: Some(race),
        ..CarCard::default()
    };
    car_card::page(game(TITLE).unwrap_or_default(), name, card)
}

//! The career car select's page for a look that lays the car select out itself (`car_card.rs`).

use nfsmw_career::economy::aftermath::{CarSelectEntry, CarStatus, car_select_info};
use nfsmw_career::economy::cooling::{HeatMeter, Segment};
use nfsmw_career::economy::markers::MarkerKind;

use super::car_lot::{Item, Key};
use super::car_lot_look::{pool_car, shown_ratings};
use super::car_select::cost_of;
use super::car_select_view::{Value, header, money_of};
use crate::career::Career;
use crate::frontend::car_card::{fact, names, page};
use crate::i18n::{game, t};
use crate::ui::theme::{CarCard, CarFact, CarHeat, HeatStep, MenuList};

/// The page `title` on the car `cursor` of `rows`.
pub(super) fn select_page(career: &Career, rows: &[Item], cursor: usize, title: String) -> MenuList {
    let Some(row) = rows.get(cursor) else { return page(title, String::new(), CarCard::default()) };
    let (name, maker) = pool_car(&row.name).map(|(car, _)| names(&car)).unwrap_or_default();
    let card = CarCard {
        maker,
        place: cursor + 1,
        count: rows.len(),
        ratings: shown_ratings(career, Some(row)),
        ..record_card(career, row)
    };
    page(title, name, card)
}

/// What the career's record of the car says: the two value lines of the original's header, the strikes, the heat and the
/// markers that could help.
fn record_card(career: &Career, row: &Item) -> CarCard {
    let Key::Owned(handle) = row.key else { return CarCard::default() };
    let Some(record) = career.stable.career_for_handle(handle) else { return CarCard::default() };
    let info = car_select_info(record, cost_of(career, handle));
    let cash = career.settings.cash;
    let release_markers = career.markers.count(MarkerKind::ImpoundRelease);
    let head = header(&info, CarSelectEntry::Plain, cash, release_markers > 0);
    let written = |value| match value {
        Value::Money(amount) => money_of(amount),
        Value::Label(label) => game(label).unwrap_or_default(),
    };
    let named = |label| game(label).unwrap_or_default();
    let short = info.status == CarStatus::Releasable && cash < info.release_cost;
    let mut facts = vec![
        CarFact { name: named(head.label_a), value: written(head.value_a), short },
        fact(named(head.label_b), written(head.value_b)),
    ];
    let markers = match info.status {
        CarStatus::Free => (t!("car-select-strike-markers"), career.markers.count(MarkerKind::ExtraStrike)),
        CarStatus::Releasable | CarStatus::Impounded => (t!("car-select-release-markers"), release_markers),
    };
    if markers.1 > 0 {
        facts.push(fact(markers.0, markers.1.to_string()));
    }
    CarCard {
        facts,
        strikes: (!head.stamp).then_some((info.strikes, info.strike_limit)),
        heat: Some(heat(&HeatMeter::of(info.heat))),
        impounded: head.stamp,
        ..CarCard::default()
    }
}

fn heat(meter: &HeatMeter) -> CarHeat {
    let mut steps = [HeatStep::Off; 10];
    for (step, segment) in steps.iter_mut().zip(&meter.segments) {
        *step = match segment {
            Segment::Off => HeatStep::Off,
            Segment::Cool => HeatStep::Cooling,
            Segment::On => HeatStep::On,
        };
    }
    CarHeat { level: meter.multiplier, steps }
}

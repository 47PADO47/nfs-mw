//! What the lists of the rap sheet show, from the career: one function per list, and one per page the main list reads
//! aloud beside its rows.

use blackbox_text::label_hash;
use nfsmw_career::rapsheet::rank::{CATEGORY_ROWS, DETAIL_TITLE_LABELS, UNRANKED};
use nfsmw_career::rapsheet::time::FLAGS_PAGE;
use nfsmw_career::rapsheet::{
    InfractionView, Page, PursuitEntry, RankingRow, RapTotals, VehicleRow, cost_rows, format_ticks, infraction_rows,
    main_button_page, preferred_vehicle, recent_vehicle_key, summary_label, vehicle_rows,
};

use super::super::main_page::serial_text;
use super::super::pages::common::{car_name, label_value, number, text_to_nul};
use super::super::pages::{ranking_detail, rankings, vehicles as database};
use crate::career::Career;
use crate::i18n::t;
use crate::ui::Text;
use crate::ui::theme::custom::notify::icon::key;
use crate::ui::theme::{
    CarFact, DEFAULT_ASPECT, MenuEntry, MenuIcon, MenuList, MenuStyle, MenuValue, PartCard, PartRow, Table, TableRow,
};

/// The six pages in the order of the main page's buttons, by the game's names of them.
const PAGES: [&str; 6] =
    ["RAP_MAIN_SUMMARY", "RAP_MAIN_VD", "RAP_MAIN_INFRACTIONS", "RAP_MAIN_CTS", "RAP_MAIN_TEP", "RAP_MAIN_RANKINGS"];
/// The icons beside them, which the game has none of, and the one of the warrant.
const PAGE_ICONS: [&str; 6] = ["summary", "car", "infraction", "cost", "pursuits", "rankings"];
pub(super) const WARRANT_ICON: &str = "warrant";
/// Texts the original's packages have in place, by the hash of their labels: "RAP SHEET", and the names of the columns of
/// the cost page.
const RAP_SHEET: u32 = 0x9316_DBC0;
const QUANTITY: u32 = 0x9041_8388;
const COST: u32 = 0x986A_3183;
/// The most cars the main list reads aloud; the page itself has them all.
const CARS_SHOWN: usize = 14;
/// The statistics of a pursuit its sheet has as a table: all but its length and bounty, which stand over it.
const PURSUIT_STATS: [usize; 8] = [1, 2, 3, 5, 4, 6, 7, 8];

/// A list of the rap sheet with no rows.
pub(super) fn blank() -> MenuList {
    list(word(RAP_SHEET), Vec::new(), 0)
}

fn list(title: String, entries: Vec<MenuEntry>, at: usize) -> MenuList {
    MenuList {
        title,
        message: String::new(),
        selected: at.min(entries.len().saturating_sub(1)),
        entries,
        first: 0,
        hints: Vec::new(),
        style: MenuStyle::RapSheet,
        nudge: None,
        scroll: 0.0,
        aspect: DEFAULT_ASPECT,
    }
}

pub(super) fn row(label: String, price: String, card: Option<PartCard>) -> MenuEntry {
    let value = MenuValue::Part(PartRow { price, card: card.map(Box::new), ..PartRow::default() });
    MenuEntry { value, ..MenuEntry::plain(label, true) }
}

/// `entry` with the icon `id` of the look's own set.
pub(super) fn with_icon(entry: MenuEntry, id: &str) -> MenuEntry {
    MenuEntry { icon: Some(MenuIcon { texture: key(id), uv: [0.0, 0.0, 1.0, 1.0] }), ..entry }
}

/// The only row of a list with nothing in it.
fn nothing(label: &str) -> MenuEntry {
    MenuEntry::plain(caption(label), false)
}

/// The six pages, the one at `at` read aloud.
pub(super) fn main(career: &Career, at: usize) -> MenuList {
    let page = |(i, label): (usize, &&str)| {
        let name = caption(label);
        let card = (i == at).then(|| PartCard { name: name.clone(), ..aloud(career, main_button_page(i as u8 + 1)) });
        with_icon(row(name, String::new(), card), PAGE_ICONS[i])
    };
    list(word(RAP_SHEET), PAGES.iter().enumerate().map(page).collect(), at)
}

/// What `page` says, without its name.
fn aloud(career: &Career, page: Page) -> PartCard {
    match page {
        Page::Summary => summary(career),
        Page::Vehicles => cars(career),
        Page::Infractions => infractions(career),
        Page::CostToState => cost(career),
        Page::TopPursuits => pursuits(career),
        Page::Rankings => ranks(career),
        _ => PartCard::default(),
    }
}

fn totals(career: &Career) -> RapTotals {
    RapTotals::compute(&career.stable, &career.history)
}

pub(super) fn summary(career: &Career) -> PartCard {
    let totals = totals(career);
    let count = |value: u32| number(u64::from(value));
    let rows = [
        (caption("RAP_UNSERVED_INFRACTIONS"), count(totals.unserved)),
        (caption("RAP_SERVED_INFRACTIONS"), count(totals.served)),
        (caption("RAP_TOTAL_FINES_DUE"), number(totals.fines_due)),
        (t!("menus-rap-fines-paid"), number(totals.fines_paid)),
        (caption("RAP_TOTAL_EVADED_PURSUITS"), count(totals.times_evaded)),
        (caption("RAP_TOTAL_BUSTED_PURSUITS"), count(totals.times_busted)),
        (caption("RAP_CTS_DAMAGED_POLICE_VEHICLES"), count(totals.police_damaged)),
        (caption("RAP_CTS_DESTROYED_POLICE_VEHICLES"), count(totals.police_destroyed)),
    ];
    PartCard {
        lines: vec![
            label_value("RAP_CASE_FILE", &serial_text(&career.settings.serial)),
            text(&summary_label(totals.verdict())),
        ],
        price: facts(career),
        table: Table {
            rows: rows.into_iter().map(|(name, value)| line(name, String::new(), value)).collect(),
            ..Table::default()
        },
        ..PartCard::default()
    }
}

/// The two figures over the summary: the bounty and the cost to the state.
pub(super) fn facts(career: &Career) -> Vec<CarFact> {
    let totals = totals(career);
    vec![
        fact("RAP_TOTAL_BOUNTY", number(totals.bounty)),
        fact("RAP_TOTAL_COST_STATE", number(totals.cost_to_state.into())),
    ]
}

fn cars(career: &Career) -> PartCard {
    let totals = totals(career);
    let rows = vehicle_rows(&career.stable);
    let preferred = preferred_vehicle(&rows).map(|row| car_name(career, row.frontend_key));
    let recent = recent_vehicle_key(&career.history).map(|key| car_name(career, key));
    let known = [("RAP_PREFERRED_VEHICLE", preferred), ("RAP_RECENT_VEHICLE", recent)];
    let of_car = |row: &VehicleRow| {
        line(
            car_name(career, row.frontend_key),
            bare(&text(database::status_key(row.status))),
            number(row.bounty.into()),
        )
    };
    PartCard {
        lines: known.into_iter().filter_map(|(label, car)| Some(label_value(label, &car?))).collect(),
        price: vec![
            fact("RAP_CARS_MONITORED", number(totals.cars_monitored as u64)),
            fact("RAP_TOTAL_CARS_IMPOUNDED", number(totals.cars_impounded as u64)),
        ],
        table: Table {
            columns: [String::new(), String::new(), caption("RAP_VD_BOUNTY")],
            rows: rows.iter().take(CARS_SHOWN).map(of_car).collect(),
        },
        ..PartCard::default()
    }
}

fn infractions(career: &Career) -> PartCard {
    let totals = totals(career);
    let served = infraction_rows(&career.stable, InfractionView::Served);
    let rows = infraction_rows(&career.stable, InfractionView::Unserved).into_iter().zip(served);
    PartCard {
        price: vec![
            fact("RAP_TOTAL_FINES_DUE", number(totals.fines_due)),
            CarFact { name: t!("menus-rap-fines-paid"), value: number(totals.fines_paid), short: false },
        ],
        table: Table {
            columns: [String::new(), caption("RAP_US_UNSERVED"), caption("RAP_US_SERVED")],
            rows: rows
                .map(|(open, served)| line(text(open.label), number(open.shown.into()), number(served.shown.into())))
                .collect(),
        },
        ..PartCard::default()
    }
}

fn cost(career: &Career) -> PartCard {
    let rows = cost_rows(&career.history);
    PartCard {
        price: vec![fact("RAP_TOTAL_COST_STATE", number(totals(career).cost_to_state.into()))],
        table: Table {
            columns: [String::new(), word(QUANTITY), word(COST)],
            rows: rows
                .iter()
                .map(|row| line(text(row.label), number(row.quantity.into()), number(row.cost.into())))
                .collect(),
        },
        ..PartCard::default()
    }
}

fn pursuits(career: &Career) -> PartCard {
    let rows: Vec<TableRow> = best(career)
        .map(|entry| line(car_name(career, entry.car_key), length(entry), number(entry.bounty.into())))
        .collect();
    let lines = match rows.is_empty() {
        true => vec![caption("RAP_TEP_EMPTY_INFRACTION")],
        false => Vec::new(),
    };
    let columns = match rows.is_empty() {
        true => Default::default(),
        false => [String::new(), caption("RAP_TEP_PURSUIT_LENGTH"), caption("RAP_TEP_BOUNTY")],
    };
    PartCard { lines, table: Table { columns, rows }, ..PartCard::default() }
}

fn ranks(career: &Career) -> PartCard {
    let single = ranks_in(career, false).into_iter().zip(ranks_in(career, true));
    let rows = single
        .zip(CATEGORY_ROWS)
        .map(|((single, life), stat)| line(caption(DETAIL_TITLE_LABELS[stat]), rank_text(single), rank_text(life)));
    PartCard {
        table: Table {
            columns: [String::new(), t!("menus-rap-one-pursuit"), t!("menus-rap-career")],
            rows: rows.collect(),
        },
        ..PartCard::default()
    }
}

/// The player's ranks in the order of the categories, over the career or in one pursuit.
fn ranks_in(career: &Career, lifetime: bool) -> Vec<u8> {
    rankings::categories(career.data.ranks.as_ref(), &career.stable, &career.history, lifetime)
}

/// The best pursuits there are.
fn best(career: &Career) -> impl Iterator<Item = &PursuitEntry> {
    career.history.top.iter().filter(|entry| entry.is_used())
}

fn length(entry: &PursuitEntry) -> String {
    format_ticks(entry.ticks, FLAGS_PAGE)
}

/// The player's cars, what the police know of the one at `at` beside them.
pub(super) fn vehicles(career: &Career, at: usize) -> MenuList {
    let cars = vehicle_rows(&career.stable);
    let at = at.min(cars.len().saturating_sub(1));
    let of_car = |(i, car): (usize, &VehicleRow)| {
        let name = car_name(career, car.frontend_key);
        let card = (i == at).then(|| vehicle(name.clone(), car));
        row(name, String::new(), card)
    };
    let mut rows: Vec<MenuEntry> = cars.iter().enumerate().map(of_car).collect();
    if rows.is_empty() {
        rows.push(nothing("RAP_VD_NO_CAR_ON_RECORD"));
    }
    list(caption(PAGES[1]), rows, at)
}

fn vehicle(name: String, car: &VehicleRow) -> PartCard {
    let rows = [
        ("RAP_VD_UNSERVED_INFRACTIONS", car.unserved),
        ("RAP_VD_TIMES_EVADED", car.evaded.into()),
        ("RAP_VD_TIMES_BUSTED", car.busted.into()),
    ];
    PartCard {
        name,
        lines: vec![bare(&text(database::status_key(car.status)))],
        price: vec![
            fact("RAP_VD_BOUNTY", number(car.bounty.into())),
            fact("RAP_VD_OUTSTANDING_FINES", number(car.outstanding_fines.into())),
        ],
        table: Table {
            rows: rows.map(|(label, value)| line(caption(label), String::new(), number(value.into()))).into(),
            ..Table::default()
        },
        ..PartCard::default()
    }
}

/// The best pursuits, the one at `at` in full.
pub(super) fn top_pursuits(career: &Career, at: usize) -> MenuList {
    let count = best(career).count();
    let at = at.min(count.saturating_sub(1));
    let of_pursuit = |(i, entry): (usize, &PursuitEntry)| {
        let name = car_name(career, entry.car_key);
        let card = (i == at).then(|| PartCard { name: name.clone(), ..pursuit(entry) });
        row(format!("{}  {name}", i + 1), String::new(), card)
    };
    let mut rows: Vec<MenuEntry> = best(career).enumerate().map(of_pursuit).collect();
    if rows.is_empty() {
        rows.push(nothing("RAP_TEP_EMPTY_INFRACTION"));
    }
    list(caption(PAGES[4]), rows, at)
}

fn pursuit(entry: &PursuitEntry) -> PartCard {
    let of_stat =
        |stat: usize| line(caption(DETAIL_TITLE_LABELS[stat]), String::new(), number(statistic(entry, stat).into()));
    PartCard {
        lines: vec![label_value("RAP_PURSUIT_ID", &text_to_nul(&entry.case_id))],
        price: vec![fact("RAP_TEP_BOUNTY", number(entry.bounty.into())), fact("RAP_TEP_PURSUIT_LENGTH", length(entry))],
        table: Table { rows: PURSUIT_STATS.map(of_stat).into(), ..Table::default() },
        ..PartCard::default()
    }
}

/// A pursuit's figure for statistic `stat`, the order of the ranking tables.
fn statistic(entry: &PursuitEntry, stat: usize) -> u32 {
    match stat {
        0 => entry.ticks,
        1 => entry.cops_involved,
        2 => entry.cops_damaged,
        3 => entry.cops_destroyed,
        4 => entry.spikes_dodged,
        5 => entry.roadblocks_dodged,
        6 => entry.helicopters,
        7 => entry.cost_to_state,
        8 => entry.infraction_kinds,
        _ => entry.bounty,
    }
}

/// The ten categories with the player's rank, and the board of the one at `at`.
pub(super) fn rankings(career: &Career, at: usize, lifetime: bool) -> MenuList {
    let of_category = |(i, (rank, stat)): (usize, (u8, usize))| {
        let name = caption(DETAIL_TITLE_LABELS[stat]);
        let card = (i == at).then(|| board(career, name.clone(), stat, lifetime));
        row(name, rank_text(rank), card)
    };
    let rows = ranks_in(career, lifetime).into_iter().zip(CATEGORY_ROWS).enumerate().map(of_category).collect();
    list(caption(PAGES[5]), rows, at)
}

/// Everybody's place in statistic `stat`.
fn board(career: &Career, name: String, stat: usize, lifetime: bool) -> PartCard {
    let rows = ranking_detail::rows(career.data.ranks.as_ref(), &career.stable, &career.history, stat, lifetime);
    let own = rankings::stat_value(&career.stable, &career.history, stat, lifetime);
    let car = career.history.best.get(stat).map(|best| car_name(career, best.car_key)).unwrap_or_default();
    let place = |row: RankingRow| match row {
        RankingRow::Player { rank } => TableRow {
            mine: true,
            ..line(format!("{}  {}", rank_text(rank), career.alias), car.clone(), ranking_detail::value_text(stat, own))
        },
        RankingRow::Rival { rank, rival, threshold } => line(
            format!("{rank}  {}", text(&format!("BLACKLIST_RIVAL_{rival:02}_AKA"))),
            text(&format!("BLACKLIST_RIVAL_{rival:02}_CAR")),
            ranking_detail::threshold_text(stat, threshold),
        ),
    };
    let mut rows: Vec<TableRow> = rows.into_iter().map(place).collect();
    // The cars are those of a single pursuit; a career has no one car.
    if lifetime {
        rows.iter_mut().for_each(|row| row.cells[1].clear());
    }
    PartCard {
        name,
        filters: vec![t!("menus-rap-one-pursuit"), t!("menus-rap-career")],
        filter: usize::from(lifetime),
        table: Table { rows, ..Table::default() },
        ..PartCard::default()
    }
}

fn rank_text(rank: u8) -> String {
    match rank {
        UNRANKED => "--".to_owned(),
        rank => rank.to_string(),
    }
}

pub(super) fn line(about: String, middle: String, last: String) -> TableRow {
    TableRow { cells: [about, middle, last], mine: false }
}

fn fact(label: &str, value: String) -> CarFact {
    CarFact { name: caption(label), value, short: false }
}

pub(super) fn word(hash: u32) -> String {
    Text::Game(hash).resolve().unwrap_or_default()
}

fn text(label: &str) -> String {
    word(label_hash(label))
}

/// The words of a label that has a value in it, without the place of the value and what leads to it.
fn caption(label: &str) -> String {
    let text = text(label);
    let words = text.split('%').next().unwrap_or_default();
    bare(words.trim_end().trim_end_matches([':', '$']))
}

/// A text without the marks the original's typewriter pages put around it: "> SUMMARY", "< NO RECORD >".
pub(super) fn bare(text: &str) -> String {
    text.trim_matches(|c: char| c.is_whitespace() || matches!(c, '<' | '>')).to_owned()
}

#[cfg(test)]
#[path = "sheets_tests.rs"]
pub(super) mod tests;

//! What the pages about one rival say of them, for a look that lays them out itself (`ui/theme/custom/menu/rival_sheet.rs`):
//! the reputation overview (`reputation_overview.rs`) and the rival's races (`rival_races.rs`).

use blackbox_feng::fe_hash_upper;
use nfsmw_career::blacklist::FINAL_RACE_EVENT;

use super::blacklist::{career_rows, game_text, rival_info, rival_key, start_bin, status_of};
use super::reputation_overview::{Panel, Requirement};
use super::safehouse_menu::money_text;
use crate::career::{CareerHandle, race_event_id};
use crate::frontend::custom_race::records;
use crate::frontend::quick_play::text;
use crate::i18n::game;
use crate::ui::UiAssets;
use crate::ui::theme::{
    CarFact, DEFAULT_ASPECT, MenuEntry, MenuIcon, MenuList, MenuStyle, MenuValue, PartCard, PartMark, PartRow,
    RivalNeed, RivalSheet, RivalStatus,
};

/// The labels of the overview's panel: races won, milestones and bounty, and its two columns.
const RACES: u32 = 0x80BD_DB27;
const MILESTONES: u32 = 0xA0B4_117C;
const BOUNTY: u32 = 0xC0F5_3511;
const TARGET: u32 = 0x1FFA_F539;
const CURRENT: u32 = 0x3168_C7D5;
/// The labels of the player's bounty and cash.
const TOTAL_BOUNTY: u32 = 0xCE6B_99B1;
const CASH: u32 = 0x073B_79E0;

fn text_of(label: u32) -> String {
    game(label).unwrap_or_default()
}

/// The rival of `bin`, with the picture the game has loaded for the place the page is opened in.
pub(super) fn sheet(assets: &UiAssets, bin: u8, defeated: bool) -> RivalSheet {
    let current = start_bin(super::blacklist::current_bin().unwrap_or(bin));
    let row = career_rows().into_iter().find(|row| row.bin == bin);
    let status = match (defeated, &row) {
        (true, _) => RivalStatus::Complete,
        (false, Some(row)) => status_of(row, current),
        (false, None) => RivalStatus::Locked,
    };
    let mut info = rival_info(bin, status, row.map_or(0, |row| row.bounty_needed));
    let pictures = ["", "_IG"].map(|set| fe_hash_upper(&format!("RIVAL_{bin:02}{set}")));
    info.portrait = pictures.into_iter().find(|key| assets.texture(*key).is_some()).unwrap_or(0);
    // The page is the player's to read: a rival who can be challenged is not in the dark.
    RivalSheet { name: game_text(&rival_key(bin, "NAME")), info, defeated, ..RivalSheet::default() }
}

/// What the rival asks for, as the overview's panel has it.
pub(super) fn needs(panel: &Panel) -> Vec<RivalNeed> {
    let count = |label, row: Requirement| need(label, row, row.have.to_string(), row.need.to_string());
    let money = money_text(panel.bounty.have);
    vec![
        count(RACES, panel.races),
        count(MILESTONES, panel.challenges),
        need(BOUNTY, panel.bounty, money, money_text(u64::from(panel.bounty.need))),
    ]
}

fn need(label: u32, row: Requirement, have: String, need: String) -> RivalNeed {
    RivalNeed { name: text_of(label), have, need, met: row.met() }
}

/// The names of the columns of [`needs`].
pub(super) fn columns() -> [String; 2] {
    [CURRENT, TARGET].map(text_of)
}

/// The player's bounty and cash.
pub(super) fn wallet() -> Vec<CarFact> {
    let money = CareerHandle::shared().with(|career| (career.stable.total_bounty(), career.cash()));
    let fact = |label: u32, amount: u64| CarFact { name: text_of(label), value: money_text(amount), short: false };
    money.map(|(bounty, cash)| vec![fact(TOTAL_BOUNTY, bounty), fact(CASH, u64::from(cash))]).unwrap_or_default()
}

/// One of the races a rival runs against the player.
struct Leg {
    name: String,
    icon: u32,
    /// The rival's time, empty when they have none.
    time: String,
    won: bool,
}

/// The races of the rival of `bin` (the pursuit after the last duel is a story event, not one of them). Raced again
/// (`replay`), none of them counts as won.
fn legs(bin: u8, replay: bool) -> Vec<Leg> {
    let legs = CareerHandle::shared().with(|career| {
        let Some(record) = career.blacklist.bin(bin) else { return Vec::new() };
        let leg = |event: &String| {
            let race = career.data.gameplay.races.iter().find(|race| race_event_id(race) == *event);
            let time = race.map_or(0.0, |race| race.params.rival_time);
            Leg {
                name: game(blackbox_text::label_hash(&text::track_label_key(event))).unwrap_or_else(|| event.clone()),
                icon: race.and_then(|race| race.race_type).map_or(0, text::mode_icon),
                time: match time > 0.0 {
                    true => records::time_text(Some(time)),
                    false => String::new(),
                },
                won: !replay && record.rival_races_won.contains(event),
            }
        };
        record.def.rival_events.iter().filter(|event| *event != FINAL_RACE_EVENT).map(leg).collect()
    });
    legs.unwrap_or_default()
}

/// The page of the races of the rival of `bin`: one row a race, on the next one to win. Whoever is beaten has none left.
pub(super) fn races_page(assets: &UiAssets, bin: u8, replay: bool, defeated: bool) -> MenuList {
    let legs = legs(bin, replay);
    let selected = legs.iter().position(|leg| !leg.won).unwrap_or(0);
    let rival = sheet(assets, bin, defeated && !replay);
    let entries = legs.into_iter().enumerate().map(|(i, leg)| {
        let mark = match leg.won {
            true => PartMark::Won,
            false => PartMark::None,
        };
        let card = (i == selected).then(|| {
            Box::new(PartCard { rival: Some(Box::new(rival.clone())), wallet: wallet(), ..PartCard::default() })
        });
        MenuEntry {
            value: MenuValue::Part(PartRow { part: true, mark, price: leg.time, card, ..PartRow::default() }),
            icon: Some(MenuIcon { texture: leg.icon, uv: [0.0, 0.0, 1.0, 1.0] }),
            ..MenuEntry::plain(leg.name, true)
        }
    });
    MenuList {
        title: super::blacklist::rank_title(bin).unwrap_or_default(),
        message: String::new(),
        entries: entries.collect(),
        selected,
        first: 0,
        hints: Vec::new(),
        style: MenuStyle::Tracks,
        nudge: None,
        scroll: 0.0,
        aspect: DEFAULT_ASPECT,
    }
}

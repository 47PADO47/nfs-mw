//! The race events sheet (`SafeHouseRaceSheet.fng`): only the free races of the rival's bin.
//!
//! A race is open once its bin has been entered, and done once it is won in the
//! career (`career-blacklist.md` sections 2.6 and 4.1). Accept asks `REP_SHEET_RACE_CONFIRM`; on Yes the career race
//! starts like a rival challenge does ([`Command::LaunchEvent`]).

use blackbox_text::label_hash;
use nfsmw_career::blacklist::{BinRecord, BinState, Blacklist};
use nfsmw_data::gameplay::{Race, RaceType};

use super::common::write;
use super::page::fact;
use super::{Ask, Page, Status};
use crate::career::{CareerHandle, race_event_id};
use crate::frontend::challenge_series::{Crop, map_texture};
use crate::frontend::custom_race::records;
use crate::frontend::logic::{Command, Cx};
use crate::frontend::quick_play::text;
use crate::frontend::quick_race::{self, Board};
use crate::settings::SpeedUnits;
use crate::ui::Text;
use crate::ui::theme::PartCard;
use nfsmw_career::settings::NodeState;

/// Objects of `SafeHouseRaceSheet.fng` by name hash.
const KIND_NAME: u32 = 0x9BA7_8BA2;
const KIND_ICON: u32 = 0xF97E_C5D5;
const TRACK_NAME: u32 = 0x0F2C_D475;
/// The label is localized by the package. The value comes from CopsInRace.
const POLICE: [u32; 2] = [0x9CA1_1B4A, 0x0000_9B21];
const POLICE_MINIMUM: u32 = 0x73c6_15a3;
const POLICE_MAXIMUM: u32 = 0x61d1_c5a5;
const EMPTY_TIME: u32 = 0x472a_a00a;
const BEST: u32 = 0x8FD4_1BB4;
/// The values of the average and the top speed (the labels beside them are the package's own).
const AVERAGE: u32 = 0xEBD7_F926;
const TOP: u32 = 0xDE91_45FB;
pub(super) const KMH_TO_MPH: f32 = 0.621_371;
pub(super) const KPH_LABEL: u32 = 0x8569_A25F;
pub(super) const MPH_LABEL: u32 = 0x8569_AB44;
const CASH: [u32; 2] = [0xFFBB_BF24, 0x03A8_0495];
/// The cash of the in-game twin: a group with the number and its shadow.
const CASH_IN_GAME: u32 = 0x763F_4B5B;
const DISTANCE: u32 = 0x080C_9DAA;
const LAPS_GROUP: u32 = 0xEDE0_7C9B;
const LAPS: u32 = 0x0018_B36F;
const UNLOCK_LABEL: u32 = 0xBD56_3BE5;
/// The package's own captions, for a look that sets them itself.
pub(super) const DISTANCE_LABEL: u32 = 0xB640_5466;
pub(super) const LAPS_LABEL: u32 = 0x4B5B_52C7;
pub(super) const BEST_LABEL: u32 = 0x5D40_B809;
pub(super) const AVERAGE_LABEL: u32 = 0x9592_D4FA;
pub(super) const TOP_LABEL: u32 = 0x79CE_88AF;
pub(super) const CASH_LABEL: u32 = 0xD7D1_B14F;
pub(super) const POLICE_LABEL: u32 = 0xDF69_0965;

/// Every object of the in-game twin the page writes. It has no race icon and no track name.
#[cfg(test)]
pub(super) const USED_IN_GAME: [u32; 9] =
    [KIND_NAME, POLICE[1], BEST, AVERAGE, TOP, CASH_IN_GAME, DISTANCE, LAPS_GROUP, LAPS];

/// Every object of the package the page names.
#[cfg(test)]
pub(super) fn used() -> Vec<u32> {
    let mut all = vec![KIND_NAME, KIND_ICON, TRACK_NAME, BEST, DISTANCE, LAPS_GROUP, LAPS, AVERAGE, TOP];
    all.extend(POLICE);
    all.extend(CASH);
    all
}

/// One race of the sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct RaceRow {
    /// The event id (`10.2.1`), which names the race to the career and to the language table.
    pub event: String,
    pub kind: RaceType,
    pub boss: bool,
    pub status: Status,
    /// The cash a win pays.
    pub cash: u32,
    pub cops: bool,
    pub score: NodeState,
    /// The laps the race runs, at least one.
    pub laps: u32,
    /// The route in metres, 0 when the race has no length.
    pub length: f32,
    /// The picture of the race on the city map and the part of it to show (0 and the whole picture without a track).
    pub map: u32,
    pub crop: Crop,
}

impl RaceRow {
    pub(super) fn time(&self) -> Option<f32> {
        if self.status == Status::Locked
            || !matches!(
                self.kind,
                RaceType::Sprint | RaceType::Circuit | RaceType::Knockout | RaceType::Drag | RaceType::Tollbooth
            )
        {
            return None;
        }
        let seconds = f32::from_bits(self.score.best);
        (seconds.is_finite() && seconds > 0.0).then_some(seconds)
    }
}

/// The free races of bin `bin`. Rival challenges have their own launch flow.
pub fn race_rows(blacklist: &Blacklist, races: &[Race], board: Option<&Board>, bin: u8) -> Vec<RaceRow> {
    let Some(record) = blacklist.bin(bin) else { return Vec::new() };
    record.def.races.iter().filter_map(|event| row(record, races, board, event, false)).collect()
}

fn row(record: &BinRecord, races: &[Race], board: Option<&Board>, event: &str, boss: bool) -> Option<RaceRow> {
    let race = races.iter().find(|race| race_event_id(race) == event)?;
    let track = board.and_then(|board| board.tracks.iter().find(|track| track.name == race.name));
    Some(RaceRow {
        event: event.to_owned(),
        kind: race.race_type.unwrap_or(RaceType::Sprint),
        boss,
        status: status_of(record, event, boss),
        cash: race.win_cash_value().max(0.0) as u32,
        laps: u32::try_from(race.laps).unwrap_or(1).max(1),
        cops: race.params.cops_in_race,
        score: NodeState::default(),
        length: match race.params.route_length {
            length if length > 0.0 => length,
            _ => track.map_or(0.0, |track| track.brief_length()),
        },
        map: map_texture(event),
        crop: track.map_or(Crop::WHOLE, |track| track.crop),
    })
}

/// Where a race stands: won, open or locked.
pub fn status_of(record: &BinRecord, event: &str, boss: bool) -> Status {
    let won = if boss { &record.rival_races_won } else { &record.races_won };
    if won.iter().any(|done| done == event) {
        return Status::Done;
    }
    let open = match (boss, record.state) {
        (_, None) => false,
        (false, Some(_)) => true,
        (true, Some(state)) => state != BinState::RivalLocked,
    };
    match open {
        true => Status::Open,
        false => Status::Locked,
    }
}

/// The rows of the race events sheet.
pub struct RacePage {
    bin: u8,
    rows: Vec<RaceRow>,
}

impl RacePage {
    pub(super) fn event(bin: u8, event: &str) -> Option<RaceRow> {
        Self::read(bin).rows.into_iter().find(|row| row.event == event && row.status == Status::Open)
    }

    /// The page of bin `bin` from the career being played.
    pub fn read(bin: u8) -> RacePage {
        let board = quick_race::board();
        let rows = CareerHandle::shared()
            .with(|career| {
                let mut rows = race_rows(&career.blacklist, &career.data.gameplay.races, board.as_deref(), bin);
                let scores = career.settings.nodes();
                for row in &mut rows {
                    row.score = scores.get(&row.event).unwrap_or_default();
                }
                rows
            })
            .unwrap_or_default();
        RacePage { bin, rows }
    }
}

/// The text of a game label, empty when it is missing.
pub(super) fn game_text(label: u32) -> String {
    Text::Game(label).resolve().unwrap_or_default()
}

/// How much police the race has, as the package writes it.
pub(super) fn police_text(row: &RaceRow) -> String {
    game_text(if row.cops { POLICE_MAXIMUM } else { POLICE_MINIMUM })
}

/// The best time on the race, or the game's word for none.
fn best_text(row: &RaceRow) -> String {
    match row.time() {
        Some(time) => records::time_text(Some(time)),
        None => game_text(EMPTY_TIME),
    }
}

pub(super) fn track_name(event: &str) -> String {
    Text::Game(label_hash(&text::track_label_key(event))).resolve().unwrap_or_else(|| event.to_owned())
}

impl Page for RacePage {
    fn len(&self) -> usize {
        self.rows.len()
    }

    fn status(&self, at: usize) -> Status {
        self.rows.get(at).map_or(Status::Locked, |row| row.status)
    }

    fn icon(&self, at: usize) -> Option<u32> {
        self.rows.get(at).map(|row| text::mode_icon(row.kind))
    }

    fn name(&self, at: usize) -> String {
        self.rows.get(at).map(|row| track_name(&row.event)).unwrap_or_default()
    }

    fn card(&self, at: usize, metric: bool) -> PartCard {
        let Some(row) = self.rows.get(at) else { return PartCard::default() };
        let unit = game_text(text::unit_label(metric));
        let speed_unit = game_text(if metric { KPH_LABEL } else { MPH_LABEL });
        let price = vec![
            fact(DISTANCE_LABEL, text::length_text(row.length, metric, &unit)),
            fact(LAPS_LABEL, row.laps.to_string()),
            fact(CASH_LABEL, crate::i18n::fmt::grouped(i64::from(row.cash))),
            fact(BEST_LABEL, best_text(row)),
            fact(AVERAGE_LABEL, speed_text(row.score.average_speed_kmh(), metric, &speed_unit)),
            fact(TOP_LABEL, speed_text(row.score.top_speed_kmh(), metric, &speed_unit)),
            fact(POLICE_LABEL, police_text(row)),
        ];
        PartCard {
            name: track_name(&row.event),
            lines: vec![game_text(text::mode_label(row.kind))],
            refusal: (row.status == Status::Locked).then(|| unlock_sentence(self.bin)),
            price,
            ..PartCard::default()
        }
    }

    fn heading(&self) -> u32 {
        label_hash("REP_SHEET_RACE_EVENTS")
    }

    fn fill(&self, cx: &mut Cx, at: usize) {
        let Some(row) = self.rows.get(at) else { return };
        let metric = cx.settings.speed_units == SpeedUnits::Metric;
        let unit = Text::Game(text::unit_label(metric)).resolve().unwrap_or_default();
        write(cx, KIND_NAME, &game_text(text::mode_label(row.kind)));
        if let Some(icon) = cx.object(KIND_ICON) {
            cx.rt.set_texture(icon, text::mode_icon(row.kind));
        }
        write(cx, TRACK_NAME, &track_name(&row.event));
        write(cx, POLICE[1], &police_text(row));
        write(cx, BEST, &best_text(row));
        let speed_unit = game_text(if metric { KPH_LABEL } else { MPH_LABEL });
        write(cx, AVERAGE, &speed_text(row.score.average_speed_kmh(), metric, &speed_unit));
        write(cx, TOP, &speed_text(row.score.top_speed_kmh(), metric, &speed_unit));
        for name in CASH.into_iter().chain([CASH_IN_GAME]) {
            write(cx, name, &crate::i18n::fmt::grouped(i64::from(row.cash)));
        }
        write(cx, DISTANCE, &text::length_text(row.length, metric, &unit));
        // The package alternates distance with the lap count, including single-lap events.
        cx.hide(LAPS_GROUP, false);
        write(cx, LAPS, &row.laps.to_string());
    }

    fn ask(&self, at: usize) -> Option<Ask> {
        let row = self.rows.get(at).filter(|row| row.status != Status::Locked)?;
        Some(Ask {
            label: label_hash("REP_SHEET_RACE_CONFIRM"),
            then: Command::LaunchEvent { event: row.event.clone() },
        })
    }

    fn map(&self, at: usize) -> Option<(u32, Crop)> {
        self.rows.get(at).filter(|row| row.map != 0).map(|row| (row.map, row.crop))
    }

    fn map_textures(&self) -> Vec<u32> {
        self.rows.iter().map(|row| row.map).filter(|map| *map != 0).collect()
    }

    /// The sheet starts on the first race that is not won yet.
    fn first(&self) -> usize {
        self.rows.iter().position(|row| row.status == Status::Open).unwrap_or(0)
    }
}

/// The race sheet always includes the player's unit, even before a first speed is recorded.
pub fn speed_text(kmh: Option<f32>, metric: bool, unit: &str) -> String {
    let kmh = kmh.filter(|s| s.is_finite() && *s > 0.0).unwrap_or_default();
    let value = if metric { kmh } else { kmh * KMH_TO_MPH };
    format!("{value:.2} {unit}")
}

/// `Unlock this track by beating <alias>, Blacklist member <bin>.`
fn unlock_sentence(bin: u8) -> String {
    let template = game_text(UNLOCK_LABEL);
    let alias = game_text(label_hash(&text::alias_key(bin)));
    text::fill_sentence(&template, &alias, bin)
}

#[cfg(test)]
#[path = "race_playtest.rs"]
mod playtest;

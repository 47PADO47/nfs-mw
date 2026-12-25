//! The ranking detail (`RapSheetRankingsDetail.fng`): the thresholds of one statistic with the player's place among them,
//! ten rows at a time. The highlight marks the player's own row; up and down scroll the list
//! (`docs/specs/career-rapsheet-2.md` section 1.4).
//! The statistic and the view come from the rankings page through the screen memory; Back returns to the rankings.

use blackbox_feng::fe_hash_upper;
use blackbox_feng::ids::{PAD_BACK, PAD_DOWN, PAD_UP};
use nfsmw_career::rapsheet::rank::{
    DETAIL_TITLE_LABELS, TICKS_PER_SECOND, UNRANKED, initial_scroll, ranking_rows, rival_order,
};
use nfsmw_career::rapsheet::time::FLAGS_RANKING;
use nfsmw_career::rapsheet::{Page, PursuitHistory, RankingRow, Step, format_ticks};
use nfsmw_career::stable::Stable;

use nfsmw_data::rank_thresholds::RankThresholds;

use super::common::{
    Leave, RANKING_STAT, SWITCH_VIEW, back_to, car_name, header, load_views, number, put_label, put_text, put_view,
    remembered, scroll_window, show_bar, store_views,
};
use super::rankings::{rank_of, stat_value, thresholds};
use crate::career::{Career, CareerHandle};
use crate::frontend::ids::{EXIT_COMPLETE, INIT_COMPLETE};
use crate::frontend::logic::{Cx, ScreenLogic, wheel_as_rows};

/// The title label and the header name.
const TITLE: u32 = 0x8224_E17C;
const NAME: u32 = 0xEB40_6FEC;
/// The cells of the visible rows, `RANK_n`, `PLAYER_NAME_n`, `VEHICLE_n` and `TIME_n`: the hashes of row 1 and row 10.
const RANK: (u32, u32) = (0x7711_109B, 0x5933_242B);
const PLAYER_NAME: (u32, u32) = (0xBD1C_275C, 0x60A1_130C);
const VEHICLE: (u32, u32) = (0x2112_BA8F, 0x436A_0C9F);
const TIME: (u32, u32) = (0x7C4B_7FFE, 0x05BB_7FEE);
/// The message that takes the highlight off every row.
const NO_ROW: u32 = 0x58B1_23F7;

/// Rows on the page at a time.
pub const VISIBLE: usize = 10;

/// The text of a threshold or the player's value: pursuit length as a time, the other statistics as numbers.
pub fn value_text(stat: usize, raw: u32) -> String {
    match stat == 0 {
        true => format_ticks(raw, FLAGS_RANKING),
        false => number(u64::from(raw)),
    }
}

/// The text of a threshold of the table. Pursuit length thresholds are seconds and show as ticks.
pub fn threshold_text(stat: usize, threshold: f32) -> String {
    match stat == 0 {
        true => format_ticks((threshold * TICKS_PER_SECOND + 0.5).trunc() as u32, FLAGS_RANKING),
        false => number(threshold.round() as u64),
    }
}

/// The rows of the page for a statistic and view.
pub fn rows(
    ranks: Option<&RankThresholds>,
    stable: &Stable,
    history: &PursuitHistory,
    stat: usize,
    lifetime: bool,
) -> Vec<RankingRow> {
    let Some(table) = thresholds(ranks, stat, lifetime) else { return Vec::new() };
    let player = rank_of(ranks, stable, history, stat, lifetime);
    ranking_rows(player, &table, &rival_order(stat, lifetime))
}

/// The window's first row when the page opens: scrolled down until the player's row, `player`, is in view.
pub fn opening_top(player: usize, len: usize) -> usize {
    let rank = (player + 1).min(usize::from(u8::MAX)) as u8;
    usize::from(initial_scroll(rank)).min(len.saturating_sub(VISIBLE))
}

/// The message that marks the player's row: its place in the window (`POS1` to `POS10`), or none of them.
pub fn highlight_message(player: usize, first: usize) -> u32 {
    match player.checked_sub(first) {
        Some(slot) if slot < VISIBLE => fe_hash_upper(&format!("POS{}", slot + 1)),
        _ => NO_ROW,
    }
}

/// A cell of the window's row `n` (1 to 10). Rows 1 to 9 are consecutive hashes, row 10 has its own.
fn cell(cells: (u32, u32), n: u32) -> u32 {
    match n {
        10 => cells.1,
        _ => cells.0 + n - 1,
    }
}

/// The position of the player's row, 0 to 15 (its rank minus one).
pub fn player_index(rows: &[RankingRow]) -> usize {
    rows.iter().position(|row| matches!(row, RankingRow::Player { .. })).unwrap_or(0)
}

/// What the page shows: the statistic, the view and the rows with what the player's row names.
pub struct Board {
    pub stat: usize,
    pub lifetime: bool,
    pub rows: Vec<RankingRow>,
    pub name: String,
    pub value: u32,
    /// The car of the player's best pursuit (single pursuit view only).
    pub car: String,
}

fn build(career: &Career, stat: usize, lifetime: bool) -> Board {
    let ranks = career.data.ranks.as_ref();
    let car = match (lifetime, career.history.best.get(stat)) {
        (false, Some(best)) => car_name(career, best.car_key),
        _ => String::new(),
    };
    Board {
        stat,
        lifetime,
        rows: rows(ranks, &career.stable, &career.history, stat, lifetime),
        name: career.alias.clone(),
        value: stat_value(&career.stable, &career.history, stat, lifetime),
        car,
    }
}

/// The ranking detail page.
pub struct RankingDetailPage {
    board: Board,
    /// The position of the player's row in the list.
    player: usize,
    /// The first row on the page.
    top: usize,
    leave: Leave,
}

impl RankingDetailPage {
    pub fn new() -> Self {
        Self {
            board: Board {
                stat: 0,
                lifetime: false,
                rows: Vec::new(),
                name: String::new(),
                value: 0,
                car: String::new(),
            },
            player: 0,
            top: 0,
            leave: Leave::default(),
        }
    }

    /// Builds the board for the current statistic and view, and puts the list where it opens.
    fn load(&mut self, cx: &mut Cx) {
        let (stat, lifetime) = (self.board.stat, self.board.lifetime);
        CareerHandle::shared().with(|career| {
            header(cx, career, NAME);
            self.board = build(career, stat, lifetime);
        });
        self.player = player_index(&self.board.rows);
        self.top = opening_top(self.player, self.board.rows.len());
    }

    fn paint(&self, cx: &mut Cx) {
        put_label(cx, TITLE, DETAIL_TITLE_LABELS.get(self.board.stat).copied().unwrap_or(""));
        put_view(cx, self.board.lifetime);
        for slot in 0..VISIBLE {
            let n = slot as u32 + 1;
            match self.board.rows.get(self.top + slot) {
                Some(row) => self.paint_row(cx, n, row),
                None => clear_row(cx, n),
            }
        }
        show_bar(cx, self.top, self.board.rows.len(), VISIBLE);
        self.highlight(cx);
    }

    fn highlight(&self, cx: &mut Cx) {
        cx.rt.post_to_package(cx.package, highlight_message(self.player, self.top));
    }

    fn paint_row(&self, cx: &mut Cx, n: u32, row: &RankingRow) {
        let board = &self.board;
        match row {
            RankingRow::Player { rank } => {
                paint_rank(cx, cell(RANK, n), *rank);
                put_text(cx, cell(PLAYER_NAME, n), &board.name);
                put_text(cx, cell(TIME, n), &value_text(board.stat, board.value));
                match board.lifetime {
                    true => put_text(cx, cell(VEHICLE, n), ""),
                    false => put_text(cx, cell(VEHICLE, n), &board.car),
                }
            }
            RankingRow::Rival { rank, rival, threshold } => {
                put_text(cx, cell(RANK, n), &rank.to_string());
                put_label(cx, cell(PLAYER_NAME, n), &format!("BLACKLIST_RIVAL_{rival:02}_AKA"));
                put_text(cx, cell(TIME, n), &threshold_text(board.stat, *threshold));
                match board.lifetime {
                    true => put_text(cx, cell(VEHICLE, n), ""),
                    false => put_label(cx, cell(VEHICLE, n), &format!("BLACKLIST_RIVAL_{rival:02}_CAR")),
                }
            }
        }
    }

    fn step(&mut self, cx: &mut Cx, step: Step) {
        self.top = scroll_window(self.top, step, self.board.rows.len(), VISIBLE);
        self.paint(cx);
    }

    /// The switch key toggles this page's own view, then the rows are built again.
    fn toggle(&mut self, cx: &mut Cx) {
        let mut views = load_views(cx);
        views.toggle_detail();
        store_views(cx, views);
        self.board.lifetime = views.detail_lifetime;
        self.load(cx);
        self.paint(cx);
    }

    fn leave_to_rankings(&mut self, cx: &mut Cx) {
        let mut views = load_views(cx);
        views.close_detail();
        store_views(cx, views);
        self.leave.start(cx, back_to(Page::RankingDetail(self.board.stat as u8)));
    }
}

/// A rank cell: the number, or "--" when the player is unranked.
fn paint_rank(cx: &mut Cx, slot: u32, rank: u8) {
    match rank == UNRANKED {
        true => put_label(cx, slot, "RAP_RANKINGS_UNRANKED_RANK"),
        false => put_text(cx, slot, &rank.to_string()),
    }
}

fn clear_row(cx: &mut Cx, n: u32) {
    for cells in [RANK, PLAYER_NAME, VEHICLE, TIME] {
        put_text(cx, cell(cells, n), "");
    }
}

impl ScreenLogic for RankingDetailPage {
    fn start(&mut self, cx: &mut Cx) {
        self.board.stat = remembered(cx, RANKING_STAT).unwrap_or(0).min(9);
        self.board.lifetime = load_views(cx).detail_lifetime;
        self.load(cx);
        self.paint(cx);
    }

    fn scroll(&mut self, cx: &mut Cx, steps: i32) {
        wheel_as_rows(self, cx, steps);
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        match message {
            PAD_UP => self.step(cx, Step::Up),
            PAD_DOWN => self.step(cx, Step::Down),
            SWITCH_VIEW => self.toggle(cx),
            PAD_BACK => self.leave_to_rankings(cx),
            INIT_COMPLETE => self.highlight(cx),
            EXIT_COMPLETE => self.leave.finish(cx),
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "ranking_detail_tests.rs"]
mod tests;

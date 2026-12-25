//! The compact leaderboard (`docs/specs/custom-hud/race.md` section 4), slot `Leaderboard`, top-right: every row the race's
//! board has (`hud/leaders.rs` keeps the four best placed, the player's own place always among them). Each row: the
//! place, the name, and what the original's board swaps the name for every few seconds: how far ahead or behind the
//! racer is, a speed-trap race's points, or a state word for a racer out of the race. With the Advanced preset the
//! rival's row has the gap in seconds.

use blackbox_ui::{Component, DrawList, LayoutCx, Rect};

use super::super::feed::{CustomFeed, CustomFeedCell};
use super::super::layout::Anchor;
use super::super::memory::Frame;
use super::super::mode::{Detail, HudMode};
use super::super::parts::{Drawn, Parts, Row, left, right};
use super::super::shape::{LEAN, ease_out};
use super::super::text::{Label, size};
use super::super::tokens::{Motion, keys};
use super::gap::gap_size;
use super::strip::StripModel;
use crate::hud::{
    HudState, LABEL_BUSTED, LABEL_FEET, LABEL_KMH, LABEL_KNOCKED_OUT, LABEL_METRES, LABEL_MPH, LeaderWords, Leaders,
    RivalGap, game_word,
};

/// The board at scale 1: its width, a row's height and the distance between two, the cells of a row, and its text sizes.
const WIDTH: f32 = 148.0;
const ROW_HEIGHT: f32 = 16.5;
const PITCH: f32 = 18.0;
const PLACE_W: f32 = 17.0;
const NAME_W: f32 = 70.0;
const STATUS_W: f32 = 49.0;
const PLACE_SIZE: f32 = 12.5;
const NAME_SIZE: f32 = 12.0;
/// How long after one row the next slides in, seconds.
const STAGGER: f32 = 0.05;
/// The room under the board for what stacks there, at scale 1.
const BELOW: f32 = 8.0;

/// How far down a board of `rows` rows reaches at scale 1, the room under it included; nothing for no rows.
pub fn board_height(rows: usize) -> f32 {
    match rows {
        0 => 0.0,
        rows => rows as f32 * PITCH + BELOW,
    }
}

/// One row of the board.
#[derive(Clone, Debug, PartialEq)]
pub struct BoardRow {
    pub place: u32,
    pub name: String,
    pub player: bool,
    /// The original's words for the row (`Leaders::status`), or the gap's size in seconds on the rival's; `None` for the
    /// player's own.
    pub status: Option<String>,
}

/// The rows the board shows for `leaders`, the player in `place`, with the distances in metres or feet. `gap` is the
/// strip's rival gap, put on the rival's row.
pub fn board_rows(leaders: &Leaders, place: u32, metric: bool, gap: Option<&RivalGap>) -> Vec<BoardRow> {
    let words = words();
    let row = |i: usize| {
        let racer = &leaders.rows[i];
        let player = leaders.player == Some(i);
        let rival = gap.filter(|gap| !racer.busted && !racer.out && gap.name == racer.name);
        let status = match player && !leaders.speed_trap {
            true => None,
            false => Some(rival.map_or_else(|| leaders.status(i, metric, &words), gap_size)),
        };
        // The rows are the best placed in order; only the player's can be from further down.
        let at = match player {
            true => place,
            false => i as u32 + 1,
        };
        BoardRow { place: at, name: racer.name.clone(), player, status }
    };
    (0..leaders.shown_rows()).map(row).collect()
}

/// The units and state words in the game's language.
fn words() -> LeaderWords {
    let english = LeaderWords::default();
    LeaderWords {
        feet: game_word(LABEL_FEET, &english.feet),
        metres: game_word(LABEL_METRES, &english.metres),
        kmh: game_word(LABEL_KMH, &english.kmh),
        mph: game_word(LABEL_MPH, &english.mph),
        busted: game_word(LABEL_BUSTED, &english.busted),
        knocked_out: game_word(LABEL_KNOCKED_OUT, &english.knocked_out),
    }
}

/// The board's rows of the frame `hud`: none outside a race, with `race_info` off, or in a drag race, whose original HUD
/// has no board, unless the player asked for more `detail`.
pub fn rows_of(hud: &HudState, detail: Detail, race_info: bool) -> Vec<BoardRow> {
    let (Some(leaders), Some(race)) = (hud.leaders.as_ref(), hud.race) else { return Vec::new() };
    if !race_info || (hud.drag && detail == Detail::Original) {
        return Vec::new();
    }
    let gap = StripModel::of(hud, detail).and_then(|strip| strip.rival);
    board_rows(leaders, race.place, !hud.use_mph, gap.as_ref())
}

/// The Custom `Leaderboard` component.
pub struct Leaderboard {
    feed: CustomFeedCell,
    drawn: Drawn,
}

impl Leaderboard {
    pub fn new(feed: CustomFeedCell) -> Self {
        Self { feed, drawn: Drawn::default() }
    }
}

impl Component for Leaderboard {
    /// The board places itself in the HUD's frame, not in `bounds`.
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        let feed = self.feed.get();
        let frame = self.feed.memory().frame(&feed);
        self.drawn = draw(&feed, &frame, cx);
    }

    fn build(&self, out: &mut DrawList) {
        self.drawn.build(out);
    }
}

/// The board of the frame, in `Racing`: the rows step along the look's lean and slide in one after another.
fn draw(feed: &CustomFeed, frame: &Frame, cx: &LayoutCx<'_>) -> Drawn {
    let motion = Motion::for_settings(&feed.settings);
    let fade = frame.opacity(|mode| mode == HudMode::Racing, &motion);
    if fade <= 0.0 {
        return Drawn::default();
    }
    let rows = rows_of(&feed.hud, Detail::of(&feed.settings), feed.settings.race_info);
    let mut parts = Parts::new(cx, feed.frame(), &feed.settings);
    parts.fade(fade);
    let age = frame.clock.age(frame.now);
    for (i, board_row) in rows.iter().enumerate() {
        let arriving = match frame.mode() == HudMode::Racing {
            true => 1.0 - ease_out(age - i as f32 * STAGGER, 2.0 * motion.slide),
            false => 0.0,
        };
        let step = -LEAN * PITCH * i as f32;
        let offset = (step + 3.0 * motion.slide_distance * arriving, i as f32 * PITCH);
        let rect = parts.place(Anchor::TopRight, offset, (WIDTH, ROW_HEIGHT));
        parts.dim(1.0 - arriving, |parts| draw_row(parts, rect, board_row));
    }
    parts.finish()
}

/// One row in `rect`: the player's on a tile of the accent, the others on panels.
fn draw_row(parts: &mut Parts<'_>, rect: Rect, board_row: &BoardRow) {
    let (place_key, text, quiet) = match board_row.player {
        true => (keys::ON_ACCENT, keys::ON_ACCENT, keys::ON_ACCENT),
        false => (keys::TEXT_SECONDARY, keys::TEXT, keys::TEXT_SECONDARY),
    };
    match board_row.player {
        true => parts.tile(rect, keys::ACCENT),
        false => parts.panel(rect),
    }
    let mut row = Row::new(rect.min_x(), rect.min_y(), rect.h, parts.scale());
    row.skip(8.0);
    let place = Label::stencil(board_row.place.to_string(), PLACE_SIZE).colour(place_key).justify(left());
    parts.text(place, row.cell(PLACE_W));
    let cell = row.cell(NAME_W);
    let name = Label::display(board_row.name.to_uppercase(), NAME_SIZE).colour(text).justify(left());
    let name = parts.fitted(name, cell.w);
    parts.text(name, cell);
    if let Some(status) = &board_row.status {
        let cell = row.cell(STATUS_W);
        let label = Label::numeric(status.clone(), size::NOTIFICATION_LINE).colour(quiet).justify(right());
        let label = parts.fitted(label, cell.w);
        parts.text(label, cell);
    }
}

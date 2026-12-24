//! The compact leaderboard (`docs/specs/custom-hud/race.md` section 4), slot `Leaderboard`, top-right. Hidden in
//! Minimal, where the strip's position is enough. In Balanced three rows: the racer ahead, the player, the racer behind
//! (two when the player leads or is last). In Advanced every row the race's board has (`hud/leaders.rs` keeps the four
//! best placed, the player's own place always among them). Each row: the place, the name, and a state word for a racer
//! out of the race, or the gap on the rival's row where the strip shows one.

use blackbox_ui::{Component, DrawList, LayoutCx, Rect};

use super::super::feed::{CustomFeed, CustomFeedCell};
use super::super::layout::{Anchor, HudBox};
use super::super::memory::Frame;
use super::super::mode::{Detail, HudMode};
use super::super::parts::{Drawn, Parts, Row, left, right};
use super::super::shape::{LEAN, Shape, ease_out};
use super::super::text::{Label, size};
use super::super::tokens::{Motion, keys};
use super::gap::gap_size;
use super::strip::StripModel;
use crate::hud::{HudState, LABEL_BUSTED, LABEL_KNOCKED_OUT, Leaders, RivalGap, game_word};

/// The board at scale 1: its width, a row's height and the distance between two, the cells of a row, and its text sizes.
const WIDTH: f32 = 148.0;
const ROW_HEIGHT: f32 = 15.0;
const PITCH: f32 = 16.5;
const PLACE_W: f32 = 17.0;
const NAME_W: f32 = 70.0;
const STATUS_W: f32 = 49.0;
const PLACE_SIZE: f32 = 12.5;
const NAME_SIZE: f32 = 12.0;
/// The tick on the player's row.
const TICK: f32 = 3.0;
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
    /// `K.O.` or `BUSTED` for a racer out of the race, else the gap's size on the rival's row (the row is over or under
    /// the player's, which says the side; the strip has it in words); `None` for the others.
    pub status: Option<String>,
}

/// The rows the board shows for `leaders`, the player in `place`, at `detail`. `gap` is the strip's rival gap, put on
/// the rival's row.
pub fn board_rows(leaders: &Leaders, place: u32, detail: Detail, gap: Option<&RivalGap>) -> Vec<BoardRow> {
    let shown = leaders.shown_rows();
    let window = match detail {
        Detail::Minimal => 0..0,
        Detail::Advanced => 0..shown,
        // The racer ahead, the player and the racer behind; the first three when the board has no row for the player.
        Detail::Balanced => match leaders.player {
            Some(at) => at.saturating_sub(1)..(at + 2).min(shown),
            None => 0..shown.min(3),
        },
    };
    let row = |i: usize| {
        let racer = &leaders.rows[i];
        let player = leaders.player == Some(i);
        let status = match (racer.busted, racer.out) {
            (true, _) => Some(game_word(LABEL_BUSTED, "BUSTED")),
            (false, true) => Some(game_word(LABEL_KNOCKED_OUT, "K.O.")),
            (false, false) => gap.filter(|gap| !player && gap.name == racer.name).map(gap_size),
        };
        // The rows are the best placed in order; only the player's can be from further down.
        let at = match player {
            true => place,
            false => i as u32 + 1,
        };
        BoardRow { place: at, name: racer.name.clone(), player, status }
    };
    window.filter(|&i| i < leaders.rows.len()).map(row).collect()
}

/// The board's rows of the frame `hud` (none outside a race or with `race_info` off).
pub fn rows_of(hud: &HudState, detail: Detail, race_info: bool) -> Vec<BoardRow> {
    let (Some(leaders), Some(race)) = (hud.leaders.as_ref(), hud.race) else { return Vec::new() };
    if !race_info {
        return Vec::new();
    }
    let gap = StripModel::of(hud, detail).and_then(|strip| strip.rival);
    board_rows(leaders, race.place, detail, gap.as_ref())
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
    let mut parts = Parts::new(cx, HudBox::new(feed.screen, feed.settings.scale), &feed.settings);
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

/// One row in `rect`, on a dark ground that runs out to the left: the player's has a tick and its place in the accent, and
/// is the brighter one.
fn draw_row(parts: &mut Parts<'_>, rect: Rect, board_row: &BoardRow) {
    let (place_key, text, quiet, depth) = match board_row.player {
        true => (keys::ACCENT, keys::TEXT, keys::TEXT, 0.78),
        false => (keys::TEXT_SECONDARY, keys::TEXT_SECONDARY, keys::TEXT_SECONDARY, 0.5),
    };
    let ground = match parts.high_contrast() {
        true => [parts.colour(keys::SURFACE, 1.0); 2],
        false => [parts.colour(keys::INK, 0.35 * depth), parts.colour(keys::INK, depth)],
    };
    let mut shape = Shape::new().shaded(rect, ground);
    if board_row.player {
        let tick = Rect::new(rect.min_x(), rect.y, TICK * parts.scale(), rect.h);
        shape = shape.slab(tick, parts.colour(keys::ACCENT, 1.0));
    }
    parts.shape(shape);
    let mut row = Row::new(rect.min_x(), rect.min_y(), rect.h, parts.scale());
    row.skip(6.0);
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

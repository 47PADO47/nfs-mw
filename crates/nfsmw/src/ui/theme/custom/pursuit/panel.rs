//! The pursuit panel (`docs/specs/custom-hud/pursuit.md` section 2), slot `PursuitMeter`, top-right:
//!
//! ```text
//!  ▰▰▰▰ red ▰▰▰▰▰▰▰▰ blue ▰▰▰▰
//!  PURSUIT               HEAT 3
//!  02:14  +12,500       ▮▮▮▯▯
//! ```
//!
//! A police light bar runs over it, its two halves breathing in turn while a cop has the player in sight; they rest
//! when contact is lost, and never flash. The status is a word in white, and the light bar
//! carries the colours; Search adds when the police last saw the player, and Cooldown is in `nav`. A heat level up stamps the
//! number once. The cost to the state comes up under the panel for a moment when it rises (Advanced keeps it there). The way the chase is going, busted or away, is the meter at the bottom centre (`meter.rs`).
//!
//! In a race the race layout keeps the screen, and the chase is a compact strip (the status row only) stacked under the
//! leaderboard. At Escaped and Busted the panel leaves; the banner shows the end card (`end_card.rs`).

use blackbox_ui::{Component, DrawList, LayoutCx, Rect};

use super::super::feed::{CustomFeed, CustomFeedCell};
use super::super::layout::{Anchor, HudBox};
use super::super::memory::Frame;
use super::super::mode::{Detail, HudMode};
use super::super::parts::{Drawn, Parts, edges, left, right};
use super::super::race::leaderboard::{board_height, rows_of};
use super::super::shape::Shape;
use super::super::text::{Label, size};
use super::super::tokens::{Motion, keys, ramp};
use super::super::words::{clock, grouped};
use super::meter;
use super::model::{HEAT_SEGMENTS, PanelModel, Status};
use crate::i18n::t;

/// The panel at scale 1: its width, the light bar, the room under it, the status row, the clock's row and a detail line.
const WIDTH: f32 = 148.0;
const LIGHTS: f32 = 3.0;
const LIGHTS_GAP: f32 = 5.0;
const STATUS_ROW: f32 = 16.0;
const CLOCK_ROW: f32 = 15.0;
const LINE: f32 = 12.0;
/// The text sizes: the status, the clock and the bounty.
const STATUS_SIZE: f32 = 17.0;
const CLOCK_SIZE: f32 = 14.0;
/// The heat's column, its number's size (in a race too) and its segments.
const HEAT_WIDTH: f32 = 46.0;
const HEAT_SIZE: f32 = 32.0;
const HEAT_SIZE_COMPACT: f32 = 19.0;
const SEGMENTS: f32 = 3.0;
/// The heat number's growth at a high heat, and at the start of a new level's stamp.
const HIGH_HEAT_GROWTH: f32 = 1.12;
const STAMP_GROWTH: f32 = 0.5;
/// How long the two halves of the light bar take to breathe once, seconds, and their least light.
const LIGHTS_SECS: f32 = 1.1;
const LIGHTS_LOW: f32 = 0.22;
/// How long the cost to the state stays up after it rose, seconds, and how long it takes to go.
const COST_SECS: f32 = 3.0;
const COST_FADE: f32 = 0.4;

/// The Custom `PursuitMeter` component.
pub struct PursuitPanel {
    feed: CustomFeedCell,
    drawn: Drawn,
}

impl PursuitPanel {
    pub fn new(feed: CustomFeedCell) -> Self {
        Self { feed, drawn: Drawn::default() }
    }
}

impl Component for PursuitPanel {
    /// The panel places itself in the HUD's frame, not in `bounds`.
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        let feed = self.feed.get();
        let frame = self.feed.memory().frame(&feed);
        self.drawn = draw(&feed, &frame, cx);
    }

    fn build(&self, out: &mut DrawList) {
        self.drawn.build(out);
    }
}

/// Whether the panel shows in `mode`: a running chase outside a race, or any chase in a race (as the compact strip).
fn shows(mode: HudMode) -> bool {
    matches!(mode, HudMode::Racing) || mode.pursuit_phase().and_then(Status::of).is_some()
}

/// The panel of the frame; nothing when no chase runs.
fn draw(feed: &CustomFeed, frame: &Frame, cx: &LayoutCx<'_>) -> Drawn {
    let motion = Motion::for_settings(&feed.settings);
    let detail = Detail::of(&feed.settings);
    let Some(model) = PanelModel::of(&feed.hud, detail, feed.settings.pursuit_info) else { return Drawn::default() };
    let fade = frame.opacity(shows, &motion);
    if fade <= 0.0 {
        return Drawn::default();
    }
    let mut parts = Parts::new(cx, HudBox::new(feed.screen, feed.settings.scale), &feed.settings);
    parts.fade(fade);
    let in_race = frame.mode() == HudMode::Racing;
    // In a race the chase stacks under the leaderboard.
    let below = match in_race {
        true => board_height(rows_of(&feed.hud, detail, feed.settings.race_info).len()),
        false => 0.0,
    };
    let rows = match in_race {
        true => Vec::new(),
        false => detail_rows(&model),
    };
    let t = feed.settings.text_size;
    let clock_row = match in_race {
        true => 0.0,
        false => CLOCK_ROW * t,
    };
    let height = LIGHTS + LIGHTS_GAP + STATUS_ROW * t + clock_row + LINE * t * rows.len() as f32;
    let rect = parts.place(Anchor::TopRight, (0.0, below), (WIDTH, height));
    let s = parts.scale();
    parts.shade(rect);
    lights(&mut parts, Rect::new(rect.x, rect.min_y() + LIGHTS * s / 2.0, rect.w, LIGHTS * s), &model, frame, &motion);
    let top = rect.min_y() + (LIGHTS + LIGHTS_GAP) * s;
    let status = edges(rect.min_x(), top, rect.max_x() - HEAT_WIDTH * t * s, top + STATUS_ROW * t * s);
    status_word(&mut parts, status, model.status);
    let head = edges(rect.min_x(), top, rect.max_x(), status.max_y() + clock_row * s);
    heat(&mut parts, head, &model, frame, &motion);
    if !in_race {
        clock_line(&mut parts, edges(rect.min_x(), status.max_y(), status.max_x(), head.max_y()), &model);
    }
    let mut y = head.max_y();
    for (left_text, right_text) in rows {
        y += LINE * t * s;
        let line = edges(rect.min_x(), y - LINE * t * s, rect.max_x(), y);
        let words = |text| Label::label(text, size::NOTIFICATION_LINE).colour(keys::TEXT_SECONDARY);
        parts.bare(words(left_text).justify(left()), line);
        parts.bare(words(right_text).justify(right()), line);
    }
    if !in_race {
        let cost = edges(rect.min_x(), y + 3.0 * s, rect.max_x(), y + (3.0 + LINE) * t * s);
        cost_flash(&mut parts, cost, &model, frame);
    }
    meter::draw(&mut parts, &model, frame, &motion);
    parts.finish()
}

/// The light bar in `rect`: red and blue halves, breathing in turn while the chase is on, at rest otherwise.
fn lights(parts: &mut Parts<'_>, rect: Rect, model: &PanelModel, frame: &Frame, motion: &Motion) {
    let wave = 0.5 + 0.5 * (frame.now * std::f32::consts::TAU / LIGHTS_SECS).sin();
    let levels = match (model.status, motion.pulse_moves) {
        (Status::Active, true) => [wave, 1.0 - wave].map(|level| LIGHTS_LOW + (1.0 - LIGHTS_LOW) * level),
        (Status::Active, false) => [1.0; 2],
        (Status::Search | Status::Cooldown, _) => [LIGHTS_LOW; 2],
    };
    let halves = [(-1.0, keys::DANGER, levels[0]), (1.0, keys::POLICE, levels[1])];
    let gap = 3.0 * parts.scale();
    let width = (rect.w - gap) / 2.0;
    let mut shape = Shape::new();
    for (side, key, level) in halves {
        let half = Rect::new(rect.x + side * (width + gap) / 2.0, rect.y, width, rect.h);
        shape = shape
            .light((half.x, half.y), (0.6 * half.w, 5.0 * half.h), parts.colour(key, 0.45 * level * level))
            .slab(half, parts.colour(key, level));
    }
    parts.shape(shape);
}

/// The status in words.
fn status_word(parts: &mut Parts<'_>, rect: Rect, status: Status) {
    let (key, word) = match status {
        Status::Active => (keys::TEXT, t!("hud-pursuit-status-active")),
        Status::Search => (keys::TEXT, t!("hud-pursuit-status-search")),
        Status::Cooldown => (keys::NAV, t!("hud-pursuit-status-cooldown")),
    };
    let label = parts.fitted(Label::stencil(word.to_uppercase(), STATUS_SIZE).colour(key).justify(left()), rect.w);
    parts.bare(label, rect);
}

/// The chase's clock and the bounty it has earned.
fn clock_line(parts: &mut Parts<'_>, rect: Rect, model: &PanelModel) {
    let mut x = rect.min_x();
    if let Some(secs) = model.duration {
        let label = Label::stencil(clock(secs), CLOCK_SIZE).justify(left());
        let width = parts.width(&label);
        parts.bare(label, edges(x, rect.min_y(), x + width, rect.max_y()));
        x += width + 8.0 * parts.scale();
    }
    if let Some(bounty) = model.bounty {
        let label = Label::numeric(format!("+{}", grouped(bounty)), size::NOTIFICATION_LINE);
        parts.bare(label.justify(left()), edges(x, rect.min_y(), rect.max_x(), rect.max_y()));
    }
}

/// The chase's cost to the state for a few seconds after it rose, where no row of the panel shows it all the time.
fn cost_flash(parts: &mut Parts<'_>, rect: Rect, model: &PanelModel, frame: &Frame) {
    let risen = frame.marks.cost.filter(|mark| mark.previous.is_some() && model.cost_to_state.is_none());
    let Some(mark) = risen else { return };
    let shown = 1.0 - ramp(frame.age(mark.since) - COST_SECS, COST_FADE);
    if shown <= 0.0 {
        return;
    }
    let text = t!("hud-pursuit-cost", cost = grouped(mark.value));
    let label = parts.fitted(Label::label(text, size::NOTIFICATION_LINE).justify(left()), rect.w);
    parts.dim(shown, |parts| parts.bare(label, rect));
}

/// The heat at the right of `rect`: the number (larger at a high heat, stamped when it rises) with its heading, and the
/// five segments under it.
fn heat(parts: &mut Parts<'_>, rect: Rect, model: &PanelModel, frame: &Frame, motion: &Motion) {
    let Some(heat) = model.heat else { return };
    let s = parts.scale();
    let compact = rect.h < 1.3 * STATUS_ROW * parts.sizing().text_size * s;
    let size = match compact {
        true => HEAT_SIZE_COMPACT,
        false => HEAT_SIZE,
    };
    let rose = frame.marks.heat.filter(|mark| mark.previous.is_some_and(|before| before < mark.value));
    let t = rose.map_or(1.0, |mark| ramp(frame.age(mark.since), motion.pulse));
    let key = match t < 1.0 {
        true => keys::DANGER,
        false => keys::TEXT,
    };
    let stamp = match motion.pulse_moves {
        true => 1.0 + STAMP_GROWTH * (1.0 - t).powi(2),
        false => 1.0,
    };
    let grow = match model.high_heat() {
        true => HIGH_HEAT_GROWTH,
        false => 1.0,
    };
    let foot = rect.max_y() - (SEGMENTS + 3.0) * s;
    let number = Label::stencil(heat.to_string(), size * grow).colour(key).justify(right());
    let width = parts.width(&number);
    let cell = edges(rect.max_x() - width, rect.min_y(), rect.max_x(), foot);
    if t < 1.0 {
        let glow = parts.colour(keys::DANGER, 0.6 * (1.0 - t));
        parts.shape(Shape::new().light((cell.x, cell.y), (1.6 * cell.h, 1.3 * cell.h), glow));
    }
    parts.bare(Label::stencil(heat.to_string(), size * grow * stamp).colour(key).justify(right()), cell);
    let heading = Label::heading(t!("hud-pursuit-heat").to_uppercase(), size::HEADING).justify(right());
    let row = 11.0 * parts.sizing().text_size * s;
    parts.bare(heading, edges(rect.min_x(), foot - row, cell.min_x() - 4.0 * s, foot));
    let bar = edges(rect.max_x() - HEAT_WIDTH * s, rect.max_y() - SEGMENTS * s, rect.max_x(), rect.max_y());
    let on = match model.status {
        Status::Search | Status::Cooldown => keys::TEXT,
        Status::Active => keys::DANGER,
    };
    parts.segments(bar, HEAT_SEGMENTS, (heat as usize).min(HEAT_SEGMENTS), on);
}

/// The text rows under the clock: the last sighting in Search, and in Advanced the cost to the state and the units. Each
/// row is a left and a right text; a row with nothing to say is left out.
fn detail_rows(model: &PanelModel) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    if let Some(age) = model.last_seen {
        rows.push((t!("hud-pursuit-last-seen", secs = age.round() as u32), String::new()));
    }
    if let Some(cost) = model.cost_to_state {
        let units = model.units.map(|(engaged, wrecked)| t!("hud-pursuit-units", engaged = engaged, wrecked = wrecked));
        rows.push((t!("hud-pursuit-cost", cost = grouped(cost)), units.unwrap_or_default()));
    }
    rows
}

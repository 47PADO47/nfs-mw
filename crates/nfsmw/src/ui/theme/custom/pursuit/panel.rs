//! The pursuit panel (`docs/specs/custom-hud/pursuit.md` section 2), slot `PursuitMeter`, top-right:
//!
//! ```text
//!  ▰▰▰▰ red ▰▰▰▰▰▰▰▰ blue ▰▰▰▰
//! ▟ PURSUIT            ▛▟HEAT▛
//! ▟ 02:14  +12,500     ▛▟  3 ▛
//! ```
//!
//! A police light bar runs over it, its two halves breathing in turn while a cop has the player in sight; they rest
//! when contact is lost, and never flash. The status is a word in white; the light bar and
//! the heat's tile, red while a cop has the player in sight, carry the colours; Search adds when the police last saw the player, and Cooldown is in `nav`. A heat level up stamps the
//! number once. The cost to the state comes up under the panel for a moment when it rises (Advanced keeps it there). The way the chase is going, busted or away, is the meter at the bottom centre (`meter.rs`).
//!
//! In a race the race layout keeps the screen, and the chase is a compact strip (the status row only) stacked under the
//! leaderboard. At Escaped and Busted the panel leaves; the banner shows the end card (`end_card.rs`).

use blackbox_ui::{Component, DrawList, LayoutCx, Rect};

use super::super::feed::{CustomFeed, CustomFeedCell};
use super::super::layout::Anchor;
use super::super::memory::Frame;
use super::super::mode::{Detail, HudMode};
use super::super::parts::{Drawn, Parts, centred, edges, left, on, right};
use super::super::race::leaderboard::{board_height, rows_of};
use super::super::shape::{Shape, leaned};
use super::super::text::{Label, size};
use super::super::tokens::{Motion, keys, ramp};
use super::super::words::{clock, grouped};
use super::meter;
use super::model::{PanelModel, Status};
use crate::i18n::t;

/// The panel at scale 1: its width, the light bar and the room under it, the height of its body (in a race too), and a
/// detail line with the room round those lines.
const WIDTH: f32 = 160.0;
const LIGHTS: f32 = 4.0;
const LIGHTS_GAP: f32 = 1.5;
const BODY: f32 = 42.0;
const BODY_COMPACT: f32 = 20.0;
const LINE: f32 = 12.0;
const LINES_PAD: f32 = 2.0;
/// The room beside the text, and the sizes of the status, the clock and the bounty.
const PAD: f32 = 10.0;
const STATUS_SIZE: f32 = 17.0;
const CLOCK_SIZE: f32 = 14.0;
/// The heat's tile: its width, and its number's and its heading's sizes (in a race the number alone).
const HEAT_WIDTH: f32 = 40.0;
const HEAT_SIZE: f32 = 29.0;
const HEAT_SIZE_COMPACT: f32 = 17.0;
const HEAT_HEADING: f32 = 8.0;
/// The heat number's growth at a high heat, and at the start of a new level's stamp.
const HIGH_HEAT_GROWTH: f32 = 1.1;
const STAMP_GROWTH: f32 = 0.5;
/// How long the two halves of the light bar take to breathe once, seconds, and their least light.
const LIGHTS_SECS: f32 = 1.1;
const LIGHTS_LOW: f32 = 0.28;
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
    let mut parts = Parts::new(cx, feed.frame(), &feed.settings);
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
    let (s, t) = (parts.scale(), feed.settings.text_size);
    let body = match in_race {
        true => BODY_COMPACT,
        false => BODY,
    };
    let height = LIGHTS + LIGHTS_GAP + body * t;
    let rect = parts.place(Anchor::TopRight, (0.0, below), (WIDTH, height));
    let body = edges(rect.min_x(), rect.max_y() - body * t * s, rect.max_x(), rect.max_y());
    let bar = Rect::new(rect.x, rect.min_y() + LIGHTS * s / 2.0, rect.w, LIGHTS * s);
    lights(&mut parts, leaned(bar, body.y), &model, frame, &motion);
    let words = match model.heat {
        Some(heat) => {
            let tile = edges(body.max_x() - HEAT_WIDTH * t * s, body.min_y(), body.max_x(), body.max_y());
            heat_tile(&mut parts, tile, heat, in_race, (&model, frame, &motion));
            edges(body.min_x(), body.min_y(), tile.min_x() - 2.0 * s, body.max_y())
        }
        None => body,
    };
    parts.panel(words);
    let line = |from: f32, to: f32| {
        let top = words.min_y();
        let cell = edges(words.min_x() + PAD * s, top + from * words.h, words.max_x() - 4.0 * s, top + to * words.h);
        leaned(cell, words.y)
    };
    match in_race {
        true => status_word(&mut parts, line(0.0, 1.0), model.status),
        false => {
            status_word(&mut parts, line(0.10, 0.54), model.status);
            clock_line(&mut parts, line(0.52, 0.94), &model);
        }
    }
    let mut foot = body.max_y();
    if !rows.is_empty() {
        let top = foot + 2.5 * s;
        foot = top + (LINE * rows.len() as f32 + 2.0 * LINES_PAD) * t * s;
        let lines = leaned(edges(body.min_x(), top, body.max_x(), foot), body.y);
        parts.panel(lines);
        for (i, (left_text, right_text)) in rows.into_iter().enumerate() {
            let y = lines.min_y() + (LINES_PAD + LINE * (i as f32 + 0.5)) * t * s;
            let line = Rect::new(lines.x, y, lines.w - 2.0 * PAD * s, LINE * t * s);
            let words = |text| Label::label(text, size::NOTIFICATION_LINE).colour(keys::TEXT_SECONDARY);
            parts.text(words(left_text).justify(left()), line);
            parts.text(words(right_text).justify(right()), line);
        }
    }
    if !in_race {
        let cost = edges(body.min_x(), foot + 2.5 * s, body.max_x(), foot + 2.5 * s + (LINE + 3.0) * t * s);
        cost_flash(&mut parts, leaned(cost, body.y), &model, frame);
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
    let gap = 2.0 * parts.scale();
    let width = (rect.w - gap) / 2.0;
    let mut shape = Shape::new().slab(rect, parts.colour(keys::INK, 1.0));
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
    parts.text(label, rect);
}

/// The chase's clock and the bounty it has earned.
fn clock_line(parts: &mut Parts<'_>, rect: Rect, model: &PanelModel) {
    let mut x = rect.min_x();
    if let Some(secs) = model.duration {
        let label = Label::stencil(clock(secs), CLOCK_SIZE).justify(left());
        let width = parts.width(&label);
        parts.text(label, edges(x, rect.min_y(), x + width, rect.max_y()));
        x += width + 8.0 * parts.scale();
    }
    if let Some(bounty) = model.bounty {
        let label = Label::numeric(format!("+{}", grouped(bounty)), size::NOTIFICATION_LINE);
        let label = parts.fitted(label.colour(keys::TEXT_SECONDARY).justify(left()), rect.max_x() - x);
        parts.text(label, edges(x, rect.min_y(), rect.max_x(), rect.max_y()));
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
    let room = Rect { w: rect.w - 2.0 * PAD * parts.scale(), ..rect };
    let label = parts.fitted(Label::label(text, size::NOTIFICATION_LINE).justify(left()), room.w);
    parts.dim(shown, |parts| {
        parts.panel(rect);
        parts.text(label, room);
    });
}

/// The heat on its tile: the number under its heading (alone when `compact`), larger at a high heat and stamped when it
/// rises. The tile is red while a cop has the player in sight and white while none has.
fn heat_tile(
    parts: &mut Parts<'_>,
    tile: Rect,
    heat: u32,
    compact: bool,
    (model, frame, motion): (&PanelModel, &Frame, &Motion),
) {
    let key = match model.status {
        Status::Active => keys::DANGER,
        Status::Search | Status::Cooldown => keys::TEXT,
    };
    let rose = frame.marks.heat.filter(|mark| mark.previous.is_some_and(|before| before < mark.value));
    let t = rose.map_or(1.0, |mark| ramp(frame.age(mark.since), motion.pulse));
    let stamp = match motion.pulse_moves {
        true => 1.0 + STAMP_GROWTH * (1.0 - t).powi(2),
        false => 1.0,
    };
    let grow = match model.high_heat() {
        true => HIGH_HEAT_GROWTH,
        false => 1.0,
    };
    let glow = parts.colour(keys::DANGER, 0.6 * (1.0 - t));
    parts.shape(Shape::new().light((tile.x, tile.y), (1.4 * tile.w, 1.6 * tile.h), glow));
    parts.tile(tile, key);
    let (size, from) = match compact {
        true => (HEAT_SIZE_COMPACT, 0.0),
        false => (HEAT_SIZE, 0.26),
    };
    let row = |from: f32, to: f32| {
        let top = tile.min_y();
        leaned(edges(tile.min_x(), top + from * tile.h, tile.max_x(), top + to * tile.h), tile.y)
    };
    let number = Label::stencil(heat.to_string(), size * grow * stamp).colour(on(key)).justify(centred());
    parts.text(number, row(from, 1.0));
    if !compact {
        let heading = Label::heading(t!("hud-pursuit-heat").to_uppercase(), HEAT_HEADING).colour(on(key));
        parts.text(heading.justify(centred()), row(0.06, 0.32));
    }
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

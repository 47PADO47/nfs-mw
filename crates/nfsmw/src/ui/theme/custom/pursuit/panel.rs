//! The pursuit panel (`docs/specs/custom-hud/pursuit.md` section 2), slot `PursuitMeter`, top-right:
//!
//! ```text
//!  ▰▰▰▰▰ red ▰▰▰▰▰▰ blue ▰▰▰▰▰
//! ▟ PURSUIT              02:14 ▛
//! ▟  4        2        1       ▛
//! ▟ TO EVADE  DAMAGED  WRECKED ▛
//! ▟ BOUNTY             +12,500 ▛
//! ▟ BACKUP IN             0:24 ▛
//! ```
//!
//! It says what the original's board says: the clock, the three counts of cops, the chase's bounty and the backup on its
//! way, whose clock turns to the danger colour for the last [`BACKUP_CLOSE`] seconds. A milestone the chase counts for is
//! on a plate under it (`goals.rs`). The heat is on the ring round the corner map; without that map it has a tile here.
//!
//! A police light bar runs over it, its two halves breathing in turn while a cop has the player in sight; they rest
//! when contact is lost, and never flash. The cost to the state comes up under the panel for a moment when it rises (with
//! the Advanced preset it stands there, with when the police last saw the car). The way the chase is going, busted or
//! away, is the meter at the bottom centre (`meter.rs`).
//!
//! In a race the race layout keeps the screen, and the chase is a compact strip (the status row only) stacked under the
//! leaderboard. At Escaped and Busted the panel leaves; the banner shows the end card (`end_card.rs`).

use blackbox_ui::{Component, DrawList, LayoutCx, Rect};

use super::super::feed::{CustomFeed, CustomFeedCell};
use super::super::layout::Anchor;
use super::super::map::shows_heat;
use super::super::memory::Frame;
use super::super::mode::{Detail, HudMode};
use super::super::parts::{Drawn, Parts, centred, edges, left, on, right};
use super::super::race::leaderboard::{board_height, rows_of};
use super::super::shape::{Shape, leaned};
use super::super::text::{Label, size};
use super::super::tokens::{Motion, keys, ramp};
use super::super::words::{clock, grouped};
use super::model::{Cops, PanelModel, Status};
use super::{goals, meter};
use crate::i18n::t;

/// The panel at scale 1: its width, the light bar and the room under it, the height of its body (in a race too), and a
/// detail line with the room round those lines.
const WIDTH: f32 = 160.0;
const LIGHTS: f32 = 4.0;
const LIGHTS_GAP: f32 = 1.5;
const STATUS_ROW: f32 = 23.0;
const COPS_ROW: f32 = 27.0;
const BOUNTY_ROW: f32 = 16.0;
const BODY_COMPACT: f32 = 20.0;
const LINE: f32 = 12.0;
const LINES_PAD: f32 = 2.0;
/// The room beside the text, and the sizes of the status, the clock and the bounty.
const PAD: f32 = 10.0;
const STATUS_SIZE: f32 = 17.0;
const CLOCK_SIZE: f32 = 15.0;
/// A count of cops and its heading, and the bounty.
const COUNT_SIZE: f32 = 16.0;
const COUNT_HEADING: f32 = 7.5;
const BOUNTY_SIZE: f32 = 13.0;
/// The backup's clock is urgent from here, seconds.
const BACKUP_CLOSE: f32 = 10.0;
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
/// How long the count of wrecked cops stays lit after a wreck, seconds, and how much larger it starts.
const STRUCK_SECS: f32 = 0.6;
const STRUCK_GROWTH: f32 = 0.9;

/// The Custom `PursuitMeter` component.
pub struct PursuitPanel {
    feed: CustomFeedCell,
    shown: DrawList,
}

impl PursuitPanel {
    pub fn new(feed: CustomFeedCell) -> Self {
        Self { feed, shown: DrawList::new() }
    }
}

impl Component for PursuitPanel {
    /// The panel places itself in the HUD's frame, not in `bounds`.
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        let feed = self.feed.get();
        let frame = self.feed.memory().frame(&feed);
        let mut drawn = DrawList::new();
        draw(&feed, &frame, cx).build(&mut drawn);
        let fade_out = Motion::for_settings(&feed.settings).fade_out;
        self.shown = self.feed.memory().parting(|parting| parting.follow(drawn, frame.now, fade_out));
    }

    fn build(&self, out: &mut DrawList) {
        self.shown.iter().for_each(|node| out.push(node.clone()));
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
    let Some(mut model) = PanelModel::of(&feed.hud, detail, feed.settings.pursuit_info) else {
        return Drawn::default();
    };
    model.heat = model.heat.filter(|_| !shows_heat(feed));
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
        false => body_height(&model),
    };
    let height = LIGHTS + LIGHTS_GAP + body * t;
    let width = match model.heat {
        Some(_) if !in_race => WIDTH + HEAT_WIDTH * t + 2.0,
        _ => WIDTH,
    };
    let rect = parts.place(Anchor::TopRight, (0.0, below), (width, height));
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
    // Each row's cell, `height` units tall from `top` units down the panel.
    let line = |top: f32, height: f32| {
        let top = words.min_y() + top * t * s;
        let cell = edges(words.min_x() + PAD * s, top, words.max_x() - PAD * s, top + height * t * s);
        leaned(cell, words.y)
    };
    match in_race {
        true => status_word(&mut parts, line(0.0, BODY_COMPACT), model.status),
        false => board(&mut parts, line, &model, struck(frame), &motion),
    }
    let mut foot = body.max_y();
    if !rows.is_empty() {
        let top = foot + 2.5 * s;
        foot = top + (LINE * rows.len() as f32 + 2.0 * LINES_PAD) * t * s;
        let lines = leaned(edges(body.min_x(), top, body.max_x(), foot), body.y);
        parts.panel(lines);
        for (i, text) in rows.into_iter().enumerate() {
            let y = lines.min_y() + (LINES_PAD + LINE * (i as f32 + 0.5)) * t * s;
            let line = Rect::new(lines.x, y, lines.w - 2.0 * PAD * s, LINE * t * s);
            let words = Label::label(text, size::NOTIFICATION_LINE).colour(keys::TEXT_SECONDARY);
            parts.text(words.justify(left()), line);
        }
    }
    if let Some(goals) = feed.hud.milestone_board.as_ref().filter(|_| !in_race && feed.settings.pursuit_info) {
        let height = goals::height(goals, &frame.marks.goals, frame.now) * t * s;
        if height > 0.0 {
            let area = edges(body.min_x(), foot + 2.5 * s, body.max_x(), foot + 2.5 * s + height);
            goals::draw(&mut parts, (area, body.y), goals, (frame, &motion));
            foot = area.max_y();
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

/// The panel's height outside a race, for the rows `model` has.
fn body_height(model: &PanelModel) -> f32 {
    let row = |shown: bool, height: f32| match shown {
        true => height,
        false => 0.0,
    };
    let bounty = row(model.bounty.is_some(), BOUNTY_ROW);
    STATUS_ROW + row(model.cops.is_some(), COPS_ROW) + bounty + row(model.backup.is_some(), BOUNTY_ROW)
}

/// The board's rows, one under the other: the status with the chase's clock, the counts of cops, the bounty and the backup.
/// `line` gives a row's cell from how far down it is and its height.
fn board(parts: &mut Parts<'_>, line: impl Fn(f32, f32) -> Rect, model: &PanelModel, struck: f32, motion: &Motion) {
    let head = line(1.0, STATUS_ROW);
    let clock = model.duration.map(|secs| Label::stencil(clock(secs), CLOCK_SIZE).justify(right()));
    let taken = clock.as_ref().map_or(0.0, |label| parts.width(label) + 6.0 * parts.scale());
    status_word(parts, edges(head.min_x(), head.min_y(), head.max_x() - taken, head.max_y()), model.status);
    if let Some(clock) = clock {
        parts.text(clock, head);
    }
    let mut top = STATUS_ROW;
    if let Some(cops) = model.cops {
        cops_row(parts, line(top, COPS_ROW), cops, struck, motion);
        top += COPS_ROW;
    }
    if let Some(bounty) = model.bounty {
        headed(
            parts,
            line(top, BOUNTY_ROW),
            t!("hud-pursuit-bounty-label"),
            format!("+{}", grouped(bounty)),
            keys::TEXT,
        );
        top += BOUNTY_ROW;
    }
    if let Some(eta) = model.backup {
        let key = match eta <= BACKUP_CLOSE {
            true => keys::DANGER,
            false => keys::TEXT,
        };
        headed(parts, line(top, BOUNTY_ROW), t!("hud-pursuit-backup-label"), clock_up(eta), key);
    }
}

/// `m:ss` of the seconds left, counted up to the whole second as a countdown reads.
fn clock_up(secs: f32) -> String {
    clock(secs.ceil())
}

/// A heading at the left of `row` and its value at the right, in the colour `key`.
fn headed(parts: &mut Parts<'_>, row: Rect, heading: String, value: String, key: &'static str) {
    let heading = Label::heading(heading.to_uppercase(), HEAT_HEADING).colour(keys::TEXT_SECONDARY).justify(left());
    parts.text(heading, row);
    parts.text(Label::stencil(value, BOUNTY_SIZE).colour(key).justify(right()), row);
}

/// What is left of the light of the last wreck, 1 to 0.
fn struck(frame: &Frame) -> f32 {
    let rose = frame.marks.wrecked.filter(|mark| mark.previous.is_some_and(|before| before < mark.value));
    rose.map_or(0.0, |mark| 1.0 - ramp(frame.age(mark.since), STRUCK_SECS))
}

/// The three counts of cops side by side in `row`, each over its heading. The wrecked ones are stamped and lit by what is
/// left of the wreck that `struck`.
fn cops_row(parts: &mut Parts<'_>, row: Rect, cops: Cops, struck: f32, motion: &Motion) {
    let counts = [
        (cops.engaged, t!("hud-pursuit-to-evade"), 0.0),
        (cops.damaged, t!("hud-pursuit-damaged"), 0.0),
        (cops.wrecked, t!("hud-pursuit-wrecked"), struck * struck),
    ];
    let width = row.w / counts.len() as f32;
    for (i, (count, heading, lit)) in counts.into_iter().enumerate() {
        let from = row.min_x() + i as f32 * width;
        let cell =
            |a: f32, b: f32| leaned(edges(from, row.min_y() + a * row.h, from + width, row.min_y() + b * row.h), row.y);
        let grow = match motion.pulse_moves {
            true => 1.0 + STRUCK_GROWTH * lit,
            false => 1.0,
        };
        let light = parts.colour(keys::ACCENT, 0.8 * lit);
        let ground = edges(from - 4.0 * parts.scale(), row.min_y(), from + width, row.max_y());
        parts.shape(Shape::new().slab(ground, light));
        parts.text(Label::stencil(count.to_string(), COUNT_SIZE * grow).justify(left()), cell(0.0, 0.64));
        let heading =
            Label::heading(heading.to_uppercase(), COUNT_HEADING).colour(keys::TEXT_SECONDARY).justify(left());
        let heading = parts.fitted(heading, width - 3.0 * parts.scale());
        parts.text(heading, cell(0.60, 0.98));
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

/// The Advanced preset's text rows under the panel: the last sighting in Search, and the cost to the state.
fn detail_rows(model: &PanelModel) -> Vec<String> {
    let seen = model.last_seen.map(|age| t!("hud-pursuit-last-seen", secs = age.round() as u32));
    let cost = model.cost_to_state.map(|cost| t!("hud-pursuit-cost", cost = grouped(cost)));
    seen.into_iter().chain(cost).collect()
}

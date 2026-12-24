//! The race status (`docs/specs/custom-hud/race.md` section 3), slot `RaceStatus`, at the head of the top-left column:
//! the place, very large, and beside and under it only what the race computes.
//!
//! ```text
//!  2/6   LAP   TO GO
//!        2/3   4.2 KM
//!  ▰▰▰▰▰▰▰▰▰▰▱▱▱▱▱▱▱
//!  ^ 1.42 s AHEAD  VALDEZ
//! ```
//!
//! [`StripModel`] picks the fields from the frame (each present only where the race computes it); [`RaceStrip`] lays
//! them out. It arrives with a slide at `Racing`, stamps the place once when it changes, and leaves
//! when the results flow takes the race. `[custom_hud] race_info` off takes it away.

use blackbox_ui::{Component, DrawList, LayoutCx, Rect};
use glam::Vec2;
use nfsmw_data::gameplay::RaceType;

use super::super::feed::{CustomFeed, CustomFeedCell};
use super::super::layout::{Anchor, HudBox};
use super::super::map::cue;
use super::super::memory::Frame;
use super::super::mode::{Detail, HudMode};
use super::super::parts::{Drawn, Parts, centred, edges, left};
use super::super::shape::{Shape, ease_out};
use super::super::text::{Label, size};
use super::super::tokens::{Motion, keys, ramp};
use super::super::words::{clock, distance_long};
use super::gap::{Side, gap_words};
use crate::hud::{HudState, RaceHud, RaceInfo, RivalGap, shows_rival_gap};
use crate::i18n::t;
use crate::settings::SpeedUnits;

/// The lap or the checkpoint the player is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    /// A lapped race: the lap and the laps; `last` on the final lap of a race of more than one.
    Lap { now: u32, of: u32, last: bool },
    /// A sprint or checkpoint race: the gate driven to and the gates in all.
    Gate { now: u32, of: u32 },
}

/// The figure a race ranks by, where it is not the place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Figure {
    /// A speed-trap race's points.
    Points(f32),
    /// A tollbooth race's time left.
    TimeLeft(f32),
}

/// The strip's fields for one frame. A field the race does not compute is `None`.
#[derive(Clone, Debug, PartialEq)]
pub struct StripModel {
    pub place: u32,
    pub racers: u32,
    pub progress: Option<Progress>,
    /// How much of the race is done, 0 to 1; Balanced and Advanced.
    pub bar: Option<f32>,
    /// Metres of the route left; Balanced and Advanced.
    pub remaining_m: Option<f32>,
    /// The nearest rival and the gap; Balanced and Advanced, never in a race whose standing is not about time.
    pub rival: Option<RivalGap>,
    pub figure: Option<Figure>,
}

impl StripModel {
    /// The strip of `hud` at `detail`; `None` without a race readout.
    pub fn of(hud: &HudState, detail: Detail) -> Option<Self> {
        let race = hud.race?;
        let info = hud.race_info.as_ref();
        let kind = info.map(|info| info.kind);
        // A drag race shows the place and the distance only: the shift cue is its instrument.
        let drag = hud.drag || kind == Some(RaceType::Drag);
        let more = detail >= Detail::Balanced;
        let timed = kind.is_none_or(shows_rival_gap);
        Some(Self {
            place: race.place,
            racers: race.racers,
            progress: progress_of(&race, info).filter(|_| !drag),
            bar: (more && !drag).then_some(race.progress.clamp(0.0, 1.0)),
            remaining_m: info.and_then(|info| info.remaining_m).filter(|_| more || drag),
            rival: info.and_then(|info| info.rival_gap.clone()).filter(|_| more && !drag && timed),
            figure: figure_of(hud, kind),
        })
    }
}

/// The lap of a lapped race, else the gate of the route; `None` once the player is done.
fn progress_of(race: &RaceHud, info: Option<&RaceInfo>) -> Option<Progress> {
    if let Some((now, of)) = race.lap {
        return Some(Progress::Lap { now, of, last: of > 1 && now == of });
    }
    let info = info?;
    let now = info.gate?;
    (info.gates > 0).then_some(Progress::Gate { now, of: info.gates })
}

/// The figure of a speed-trap or a tollbooth race.
fn figure_of(hud: &HudState, kind: Option<RaceType>) -> Option<Figure> {
    match kind? {
        RaceType::SpeedTrap => {
            hud.context.race_points.map(|kmh| Figure::Points(if hud.use_mph { kmh * 0.621_371_2 } else { kmh }))
        }
        RaceType::Tollbooth => hud.race.map(|race| Figure::TimeLeft(race.clock)),
        _ => None,
    }
}

/// The block at scale 1: its width, the place's row and its size, the count's size, the cells beside it, the progress
/// bar, and the rival's line.
const WIDTH: f32 = 150.0;
const PLACE_ROW: f32 = 28.0;
const PLACE_SIZE: f32 = 42.0;
const COUNT_SIZE: f32 = 16.0;
const CELLS_GAP: f32 = 13.0;
const CELL_GAP: f32 = 11.0;
const CELL_VALUE: f32 = 14.0;
const BAR_GAP: f32 = 6.0;
const BAR: f32 = 3.0;
const RIVAL_ROW: f32 = 13.0;
const RIVAL_GAP: f32 = 4.0;
const RIVAL_SIZE: f32 = 12.0;
/// How far the position value grows at the start of its pulse.
const PULSE_GROWTH: f32 = 0.35;

/// The Custom `RaceStatus` component.
pub struct RaceStrip {
    feed: CustomFeedCell,
    drawn: Drawn,
}

impl RaceStrip {
    pub fn new(feed: CustomFeedCell) -> Self {
        Self { feed, drawn: Drawn::default() }
    }
}

impl Component for RaceStrip {
    /// The block places itself in the HUD's frame, not in `bounds`.
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        let feed = self.feed.get();
        let frame = self.feed.memory().frame(&feed);
        self.drawn = draw(&feed, &frame, cx);
    }

    fn build(&self, out: &mut DrawList) {
        self.drawn.build(out);
    }
}

/// The block's height at scale 1 for `model` at text size `t`.
fn height(model: &StripModel, t: f32) -> f32 {
    let bar = match model.bar {
        Some(_) => BAR_GAP + BAR,
        None => 0.0,
    };
    let rival = match model.rival {
        Some(_) => RIVAL_GAP + RIVAL_ROW * t,
        None => 0.0,
    };
    PLACE_ROW * t + bar + rival
}

/// The block of the frame: in `Racing`, with `race_info` on.
fn draw(feed: &CustomFeed, frame: &Frame, cx: &LayoutCx<'_>) -> Drawn {
    let motion = Motion::for_settings(&feed.settings);
    let fade = frame.opacity(|mode| mode == HudMode::Racing, &motion);
    if fade <= 0.0 || !feed.settings.race_info {
        return Drawn::default();
    }
    let Some(model) = StripModel::of(&feed.hud, Detail::of(&feed.settings)) else { return Drawn::default() };
    let mut parts = Parts::new(cx, HudBox::new(feed.screen, feed.settings.scale), &feed.settings);
    parts.fade(fade);
    let (s, t) = (parts.scale(), feed.settings.text_size);
    // It slides in from the edge as the race starts.
    let arriving = match frame.mode() == HudMode::Racing {
        true => 1.0 - ease_out(frame.clock.age(frame.now), 2.0 * motion.slide),
        false => 0.0,
    };
    let offset = (-2.0 * motion.slide_distance * arriving, cue::taken(&feed.hud));
    let rect = parts.place(Anchor::TopLeft, offset, (WIDTH, height(&model, t)));
    parts.shade(rect);
    let row = edges(rect.min_x(), rect.min_y(), rect.max_x(), rect.min_y() + PLACE_ROW * t * s);
    let after = place_value(&mut parts, row, &model, frame, &motion);
    let mut x = after + CELLS_GAP * s;
    for (heading, value) in cells(&model, feed.units) {
        x = cell(&mut parts, row, x, heading, value) + CELL_GAP * s;
    }
    let mut top = row.max_y();
    if let Some(done) = model.bar {
        top += BAR_GAP * s;
        parts.gauge(edges(rect.min_x(), top, rect.max_x(), top + BAR * s), done, keys::ACCENT, 0.25);
        top += BAR * s;
    }
    if let Some(gap) = &model.rival {
        top += RIVAL_GAP * s;
        rival_line(&mut parts, edges(rect.min_x(), top, rect.max_x(), top + RIVAL_ROW * t * s), gap);
    }
    parts.finish()
}

/// The place, very large, and how many race beside its foot. The place grows and settles once when it changes. Returns
/// where the row goes on, canvas units.
fn place_value(parts: &mut Parts<'_>, row: Rect, model: &StripModel, frame: &Frame, motion: &Motion) -> f32 {
    // The pulse: a held highlight, which also grows and settles unless motion is reduced.
    let pulse = frame.marks.place.filter(|mark| mark.previous.is_some()).map(|mark| frame.age(mark.since));
    let t = pulse.map_or(1.0, |age| ramp(age, 1.5 * motion.pulse));
    let colour = match t < 1.0 {
        true => keys::ACCENT,
        false => keys::TEXT,
    };
    let grow = match motion.pulse_moves {
        true => 1.0 + PULSE_GROWTH * (1.0 - t).powi(2),
        false => 1.0,
    };
    let s = parts.scale();
    let still = parts.width(&Label::stencil(model.place.to_string(), PLACE_SIZE));
    let glow = parts.colour(keys::ACCENT, 0.5 * (1.0 - t));
    parts.shape(Shape::new().light((row.min_x() + still / 2.0, row.y), (1.6 * row.h, 1.2 * row.h), glow));
    let place = Label::stencil(model.place.to_string(), PLACE_SIZE * grow).colour(colour).justify(centred());
    parts.bare(place, Rect::new(row.min_x() + still / 2.0, row.y, 2.0 * still, row.h));
    let count = Label::stencil(format!("/{}", model.racers), COUNT_SIZE).colour(keys::TEXT_SECONDARY);
    let width = parts.width(&count);
    let left_edge = row.min_x() + still + 3.0 * s;
    let foot = COUNT_SIZE / PLACE_SIZE * row.h;
    parts.bare(count.justify(left()), edges(left_edge, row.max_y() - foot, left_edge + width, row.max_y()));
    left_edge + width
}

/// The headed values beside the place: the lap or checkpoint, the way left, and the figure a race ranks by.
fn cells(model: &StripModel, units: SpeedUnits) -> Vec<(String, String)> {
    let progress = model.progress.map(|progress| match progress {
        Progress::Lap { now, of, last: true } => (t!("hud-strip-final-lap"), format!("{now}/{of}")),
        Progress::Lap { now, of, last: false } => (t!("hud-strip-lap"), format!("{now}/{of}")),
        Progress::Gate { now, of } => (t!("hud-strip-checkpoint"), format!("{now}/{of}")),
    });
    let remaining = model.remaining_m.map(|metres| (t!("hud-strip-remaining"), distance_long(metres, units)));
    let figure = model.figure.map(|figure| match figure {
        Figure::Points(points) => (t!("hud-strip-points"), format!("{points:.0}")),
        Figure::TimeLeft(secs) => (t!("hud-strip-time"), clock(secs)),
    });
    [progress, remaining, figure].into_iter().flatten().collect()
}

/// A value under its heading at `x` in `row`. Returns the cell's right edge.
fn cell(parts: &mut Parts<'_>, row: Rect, x: f32, heading: String, value: String) -> f32 {
    let heading = Label::heading(heading.to_uppercase(), size::HEADING).justify(left());
    let value = Label::numeric(value.to_uppercase(), CELL_VALUE).justify(left());
    let right_edge = x + parts.width(&heading).max(parts.width(&value));
    let split = row.min_y() + 0.42 * row.h;
    parts.bare(heading, edges(x, row.min_y(), right_edge, split));
    parts.bare(value, edges(x, split, right_edge, row.max_y()));
    right_edge
}

/// The rival: the side's chevron, the gap in words and the name.
fn rival_line(parts: &mut Parts<'_>, row: Rect, gap: &RivalGap) {
    let s = parts.scale();
    let side = Side::of(gap);
    if let Some(points) = chevron(Rect::new(row.min_x() + 4.0 * s, row.y, 8.0 * s, row.h), side, s) {
        parts.stroke(points, 2.0, keys::TEXT);
    }
    let words = Label::numeric(gap_words(gap), RIVAL_SIZE).justify(left());
    let x = row.min_x() + 13.0 * s;
    let after = x + parts.width(&words) + 6.0 * s;
    parts.bare(words, edges(x, row.min_y(), after, row.max_y()));
    let name = Label::label(gap.name.to_uppercase(), RIVAL_SIZE).colour(keys::TEXT_SECONDARY).justify(left());
    let name = parts.fitted(name, row.max_x() - after);
    parts.bare(name, edges(after, row.min_y(), row.max_x(), row.max_y()));
}

/// An up chevron for ahead, a down one for behind, in the middle of `cell`; none when level.
pub fn chevron(cell: Rect, side: Side, scale: f32) -> Option<Vec<Vec2>> {
    let (w, h) = (3.6 * scale, 2.2 * scale);
    let (x, y) = (cell.x, cell.y);
    match side {
        Side::Ahead => Some(vec![Vec2::new(x - w, y + h), Vec2::new(x, y - h), Vec2::new(x + w, y + h)]),
        Side::Behind => Some(vec![Vec2::new(x - w, y - h), Vec2::new(x, y + h), Vec2::new(x + w, y - h)]),
        Side::Level => None,
    }
}

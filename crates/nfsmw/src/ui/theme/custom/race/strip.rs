//! The race status (`docs/specs/custom-hud/race.md` section 3), slot `RaceStatus`, at the head of the top-left column:
//! the place, very large on a tile of the accent, and on panels beside and under it only what the race computes.
//!
//! ```text
//! ▟███▛ ▟ LAP   TIME   TO GO  ▛
//! ▟2/6▛ ▟ 2/3   01:24  4.2 KM ▛
//! ▰▰▰▰▰▰▰▰▰▰▱▱▱▱▱▱▱
//! ▟ ^ 1.42 s AHEAD  VALDEZ ▛
//! ```
//!
//! By default it says what the original's race board does: the place, the lap (or how much of the race is done), the race's
//! clock and the figure a race ranks by. The way left, the bar, the checkpoint and the rival are the Advanced preset's.
//!
//! [`StripModel`] picks the fields from the frame (each present only where the race computes it); [`RaceStrip`] lays
//! them out. It arrives with a slide at `Racing`, stamps the place once when it changes, and leaves
//! when the results flow takes the race. `[custom_hud] race_info` off takes it away.

use blackbox_ui::{Component, DrawList, LayoutCx, Rect};
use glam::Vec2;
use nfsmw_data::gameplay::RaceType;

use super::super::feed::{CustomFeed, CustomFeedCell};
use super::super::layout::Anchor;
use super::super::map::cue;
use super::super::memory::Frame;
use super::super::mode::{Detail, HudMode};
use super::super::parts::{Drawn, Parts, centred, edges, left};
use super::super::shape::{Shape, ease_out, leaned};
use super::super::text::Label;
use super::super::tokens::{Motion, keys, ramp};
use super::super::words::{clock, distance_long};
use super::gap::{Side, gap_words};
use crate::hud::{HudState, RaceHud, RaceInfo, RivalGap, TrialTarget, shows_rival_gap};
use crate::i18n::t;
use crate::settings::SpeedUnits;

/// The lap or the checkpoint the player is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    /// A lapped race: the lap and the laps; `last` on the final lap of a race of more than one.
    Lap { now: u32, of: u32, last: bool },
    /// A sprint or checkpoint race: the gate driven to and the gates in all; Advanced.
    Gate { now: u32, of: u32 },
    /// Any other race without laps: how much of it is done, percent.
    Done { percent: u32 },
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
    /// The race's clock, seconds; not where the figure is a clock.
    pub time: Option<f32>,
    /// How much of the race is done, 0 to 1; Advanced.
    pub bar: Option<f32>,
    /// Metres of the route left; Advanced.
    pub remaining_m: Option<f32>,
    /// The nearest rival and the gap; Advanced, never in a race whose standing is not about time.
    pub rival: Option<RivalGap>,
    pub figure: Option<Figure>,
}

impl StripModel {
    /// The strip of `hud` at `detail`; `None` without a race readout.
    pub fn of(hud: &HudState, detail: Detail) -> Option<Self> {
        let race = hud.race?;
        let info = hud.race_info.as_ref();
        let kind = info.map(|info| info.kind);
        // A drag race shows the place and the clock: the shift lights are its instrument.
        let drag = hud.drag || kind == Some(RaceType::Drag);
        let more = detail == Detail::Advanced;
        let figure = figure_of(hud, kind);
        let timed = kind.is_none_or(shows_rival_gap);
        Some(Self {
            place: race.place,
            racers: race.racers,
            progress: progress_of(&race, info, more).filter(|_| !drag),
            time: (!matches!(figure, Some(Figure::TimeLeft(_)))).then_some(race.clock),
            bar: (more && !drag).then_some(race.progress.clamp(0.0, 1.0)),
            remaining_m: info.and_then(|info| info.remaining_m).filter(|_| more),
            rival: info.and_then(|info| info.rival_gap.clone()).filter(|_| more && !drag && timed),
            figure,
        })
    }
}

/// The lap of a lapped race, else the gate of the route with `gates` (`None` once the player is done), else the share done.
fn progress_of(race: &RaceHud, info: Option<&RaceInfo>, gates: bool) -> Option<Progress> {
    if let Some((now, of)) = race.lap {
        return Some(Progress::Lap { now, of, last: of > 1 && now == of });
    }
    if !gates {
        return Some(Progress::Done { percent: (100.0 * race.progress.clamp(0.0, 1.0)) as u32 });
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

/// The block at scale 1: the row of the place and the cells, the place's tile (its least width and the room at its sides),
/// its sizes, the gaps between tile and cells and between two cells, the room at the sides of the cells' panel, the
/// progress bar, and the rival's line.
const ROW: f32 = 38.0;
const TILE: f32 = 49.0;
const TILE_PAD: f32 = 7.0;
const PLACE_SIZE: f32 = 38.0;
const COUNT_SIZE: f32 = 12.0;
const TILE_GAP: f32 = 2.0;
const CELL_GAP: f32 = 16.0;
const CELL_PAD: f32 = 11.0;
const CELL_VALUE: f32 = 17.0;
const HEADING_SIZE: f32 = 8.5;
const BAR_GAP: f32 = 2.5;
const BAR: f32 = 3.5;
const RIVAL_ROW: f32 = 15.0;
const RIVAL_GAP: f32 = 2.5;
const RIVAL_SIZE: f32 = 11.0;
const RIVAL_PAD: f32 = 8.0;
/// The most the whole block takes across: the room beside the on-screen map.
const WIDTH: f32 = 178.0;
/// How far the position value grows at the start of its pulse.
const PULSE_GROWTH: f32 = 0.3;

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

/// The block of the frame: in `Racing`, with `race_info` on.
fn draw(feed: &CustomFeed, frame: &Frame, cx: &LayoutCx<'_>) -> Drawn {
    let motion = Motion::for_settings(&feed.settings);
    let fade = frame.opacity(|mode| mode == HudMode::Racing, &motion);
    if fade <= 0.0 || !feed.settings.race_info {
        return Drawn::default();
    }
    let Some(model) = StripModel::of(&feed.hud, Detail::of(&feed.settings)) else { return Drawn::default() };
    let mut parts = Parts::new(cx, feed.frame(), &feed.settings);
    parts.fade(fade);
    let (s, t) = (parts.scale(), feed.settings.text_size);
    // It slides in from the edge as the race starts.
    let arriving = match frame.mode() == HudMode::Racing {
        true => 1.0 - ease_out(frame.clock.age(frame.now), 2.0 * motion.slide),
        false => 0.0,
    };
    let offset = (-3.0 * motion.slide_distance * arriving, cue::taken(feed));
    let row = parts.place(Anchor::TopLeft, offset, (WIDTH, ROW * t));
    let tile = match feed.hud.trial {
        Some(target) => target_tile(&mut parts, row, target),
        None => place_tile(&mut parts, row, &model, frame, &motion),
    };
    let end = cells_panel(&mut parts, tile, &cells(&model, feed.units));
    let mut top = row.max_y();
    if let Some(done) = model.bar {
        top += BAR_GAP * s;
        let bar = edges(tile.min_x(), top, end, top + BAR * s);
        parts.gauge(leaned(bar, row.y), done, keys::ACCENT);
        top = bar.max_y();
    }
    if let Some(gap) = &model.rival {
        top += RIVAL_GAP * s;
        let line = edges(tile.min_x(), top, row.max_x(), top + RIVAL_ROW * t * s);
        rival_line(&mut parts, leaned(line, row.y), gap);
    }
    parts.finish()
}

/// Use the normal accent tile for the reference. On a first run the clock and
/// progress panel starts at the left edge instead.
fn target_tile(parts: &mut Parts<'_>, row: Rect, target: TrialTarget) -> Rect {
    let (caption, time) = match target {
        TrialTarget::FirstRun => return edges(row.min_x(), row.min_y(), row.min_x(), row.max_y()),
        TrialTarget::PersonalBest(t) => (t!("options-ghost-best"), t),
        TrialTarget::CarBest(t) => (t!("trial-car-best"), t),
        TrialTarget::LastRun(t) => (t!("options-ghost-last"), t),
    };
    let value = crate::frontend::custom_race::records::time_text(Some(time));
    let heading = Label::heading(caption.to_uppercase(), HEADING_SIZE).colour(keys::ON_ACCENT).justify(centred());
    let value = Label::stencil(value, CELL_VALUE).colour(keys::ON_ACCENT).justify(centred());
    let width = parts.width(&heading).max(parts.width(&value)) + 2. * CELL_PAD * parts.scale();
    let tile = edges(row.min_x(), row.min_y(), row.min_x() + width, row.max_y());
    parts.tile(tile, keys::ACCENT);
    let at = |from: f32, to: f32| {
        leaned(edges(tile.min_x(), tile.min_y() + from * tile.h, tile.max_x(), tile.min_y() + to * tile.h), tile.y)
    };
    parts.text(heading, at(0.12, 0.40));
    parts.text(value, at(0.40, 0.92));
    tile
}

/// The place, very large, and how many race beside its foot, on a tile at the head of `row`. The tile flashes white and the
/// place grows and settles once when it changes. Returns the tile.
fn place_tile(parts: &mut Parts<'_>, row: Rect, model: &StripModel, frame: &Frame, motion: &Motion) -> Rect {
    let pulse = frame.marks.place.filter(|mark| mark.previous.is_some()).map(|mark| frame.age(mark.since));
    let t = pulse.map_or(1.0, |age| ramp(age, 1.5 * motion.pulse));
    let grow = match motion.pulse_moves {
        true => 1.0 + PULSE_GROWTH * (1.0 - t).powi(2),
        false => 1.0,
    };
    let s = parts.scale();
    let place = |size: f32| Label::stencil(model.place.to_string(), size).colour(keys::ON_ACCENT).justify(centred());
    let count = Label::stencil(format!("/{}", model.racers), COUNT_SIZE).colour(keys::ON_ACCENT).justify(left());
    let (still, beside) = (parts.width(&place(PLACE_SIZE)), parts.width(&count));
    let words = still + 2.0 * s + beside;
    let width = (words + 2.0 * TILE_PAD * s).max(TILE * s);
    let tile = edges(row.min_x(), row.min_y(), row.min_x() + width, row.max_y());
    parts.tile(tile, keys::ACCENT);
    let flash = parts.colour(keys::TEXT, 1.0 - t);
    parts.shape(Shape::new().slab(tile, flash));
    let from = tile.x - words / 2.0;
    let middle = Rect::new(from + still / 2.0, tile.y, 2.0 * still, tile.h);
    parts.text(place(PLACE_SIZE * grow), middle);
    // The count stands on the place's foot, which is as far under the middle as half the digits' height.
    let foot = tile.y + 0.36 * PLACE_SIZE / ROW * tile.h;
    let low = Rect::new(from + words - beside / 2.0, foot - 0.36 * COUNT_SIZE / ROW * tile.h, beside, tile.h);
    parts.text(count, leaned(low, tile.y));
    tile
}

/// The headed values on a panel beside `tile`. Returns where the row ends; the tile's own end without any value.
fn cells_panel(parts: &mut Parts<'_>, tile: Rect, cells: &[(String, String)]) -> f32 {
    if cells.is_empty() {
        return tile.max_x();
    }
    let s = parts.scale();
    let labels: Vec<(Label, Label, f32)> = cells
        .iter()
        .map(|(heading, value)| {
            let heading = Label::heading(heading.to_uppercase(), HEADING_SIZE).justify(left());
            let value = Label::stencil(value.to_uppercase(), CELL_VALUE).justify(left());
            let width = parts.width(&heading).max(parts.width(&value));
            (heading, value, width)
        })
        .collect();
    let gaps = CELL_GAP * (labels.len() - 1) as f32 * s;
    let words = labels.iter().map(|(.., width)| width).sum::<f32>() + gaps;
    let from = tile.max_x() + TILE_GAP * s;
    let panel = edges(from, tile.min_y(), from + words + 2.0 * CELL_PAD * s, tile.max_y());
    parts.panel(panel);
    let mut x = panel.min_x() + CELL_PAD * s;
    for (heading, value, width) in labels {
        let row = |from: f32, to: f32| {
            let top = panel.min_y();
            leaned(edges(x, top + from * panel.h, x + width, top + to * panel.h), panel.y)
        };
        parts.text(heading, row(0.12, 0.40));
        parts.text(value, row(0.40, 0.92));
        x += width + CELL_GAP * s;
    }
    panel.max_x()
}

/// The headed values beside the place: the lap, checkpoint or share done, the clock, the way left, and the figure a race
/// ranks by.
fn cells(model: &StripModel, units: SpeedUnits) -> Vec<(String, String)> {
    let progress = model.progress.map(|progress| match progress {
        Progress::Lap { now, of, last: true } => (t!("hud-strip-final-lap"), format!("{now}/{of}")),
        Progress::Lap { now, of, last: false } => (t!("hud-strip-lap"), format!("{now}/{of}")),
        Progress::Gate { now, of } => (t!("hud-strip-checkpoint"), format!("{now}/{of}")),
        Progress::Done { percent } => (t!("hud-strip-complete"), format!("{percent}%")),
    });
    let time = model.time.map(|secs| (t!("hud-strip-clock"), clock(secs)));
    let remaining = model.remaining_m.map(|metres| (t!("hud-strip-remaining"), distance_long(metres, units)));
    let figure = model.figure.map(|figure| match figure {
        Figure::Points(points) => (t!("hud-strip-points"), format!("{points:.0}")),
        Figure::TimeLeft(secs) => (t!("hud-strip-time"), clock(secs)),
    });
    [progress, time, remaining, figure].into_iter().flatten().collect()
}

/// The rival on a panel at the head of `row`: the side's chevron, the gap in words and the name.
fn rival_line(parts: &mut Parts<'_>, row: Rect, gap: &RivalGap) {
    let s = parts.scale();
    let words = Label::numeric(gap_words(gap), RIVAL_SIZE).justify(left());
    let sign = row.min_x() + RIVAL_PAD * s;
    let from = sign + 12.0 * s;
    let after = from + parts.width(&words) + 7.0 * s;
    let name = Label::label(gap.name.to_uppercase(), RIVAL_SIZE).colour(keys::TEXT_SECONDARY).justify(left());
    let name = parts.fitted(name, row.max_x() - RIVAL_PAD * s - after);
    let end = after + parts.width(&name);
    parts.panel(edges(row.min_x(), row.min_y(), end + RIVAL_PAD * s, row.max_y()));
    if let Some(points) = chevron(Rect::new(sign + 3.0 * s, row.y, 8.0 * s, row.h), Side::of(gap), s) {
        parts.stroke(points, 2.0, keys::ACCENT);
    }
    parts.text(words, edges(from, row.min_y(), after, row.max_y()));
    parts.text(name, edges(after, row.min_y(), end, row.max_y()));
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

//! The milestones a career chase counts for, on a plate of their own under the pursuit panel
//! (`docs/specs/custom-hud/pursuit.md` section 2.1), as the original's milestone board has them:
//!
//! ```text
//! ▟ [icon] icon  icon  icon✓  1/4 ▛
//! ▟                          DONE ▛
//! ▟ TRADE PAINT              3/10 ▛
//! ▟ ▬▬▬▬▬▬▬▬▬─────────────────── ▛
//! ```
//!
//! The icons are the game's own. The one in the light has a plate, and its name, its progress and a bar stand under them.
//! A value that rises lights that plate up and its bar runs on from where it was. A milestone reached in the chase says so
//! in the success colour for a moment and gets its tick; from then on its icon is dimmed. Which one is in the light is
//! `goal_track.rs`. Once all are done only the icons are left.

use blackbox_ui::{Component, DEFAULT_Z, Image, LayoutCx, Rect, Skin};
use glam::Vec2;

use super::super::art;
use super::super::memory::Frame;
use super::super::parts::{Parts, edges, left, right};
use super::super::shape::{Shape, ease_back, ease_out, leaned};
use super::super::text::Label;
use super::super::tokens::{Motion, keys, ramp};
use super::goal_track::{Goals, REACHED_SECS};
use crate::hud::{BoardSlot, MILESTONE_SLOTS, MilestoneBoard, milestone_progress};
use crate::i18n::t;

/// The two rows at scale 1: the icons, and the progress of the one in the light.
const ICONS_ROW: f32 = 27.0;
const PROGRESS_ROW: f32 = 21.0;
/// The room at the ends, an icon's side, and the cell it stands in.
const PAD: f32 = 10.0;
const ICON: f32 = 21.0;
const CELL: f32 = 27.0;
/// The side of a tick's square, its outline included.
const TICK: f32 = 14.0;
/// The bar: its height, and how far its middle is above the plate's foot.
const BAR: f32 = 2.6;
const BAR_UP: f32 = 4.6;
/// The text sizes: the count of the done ones and its heading, a milestone's name, its value and its goal.
const COUNT: f32 = 14.0;
const HEADING: f32 = 7.5;
const NAME: f32 = 9.0;
const VALUE: f32 = 13.0;
const GOAL: f32 = 10.0;
/// How strongly an icon stands: done, open, and in the light.
const DONE: f32 = 0.32;
const OPEN: f32 = 0.72;
const LIT: f32 = 1.0;
/// The white of the plate in the light and of the bar's empty part.
const PLATE: f32 = 0.13;
const TRACK: f32 = 0.2;
/// Seconds a plate's light takes to go, a tick to land, and the bar to run on to a new value.
const FLASH: f32 = 0.9;
const STAMP: f32 = 0.35;
const RUN: f32 = 0.45;

/// The plate's height at scale 1 for `board`, nothing for a board with no milestones.
pub fn height(board: &MilestoneBoard, goals: &Goals, now: f32) -> f32 {
    match (board.slots.is_empty(), goals.lit(now)) {
        (true, _) => 0.0,
        (false, None) => ICONS_ROW,
        (false, Some(_)) => ICONS_ROW + PROGRESS_ROW,
    }
}

/// Draws the plate over `area`, which leans about `about`.
pub fn draw(
    parts: &mut Parts<'_>,
    (area, about): (Rect, f32),
    board: &MilestoneBoard,
    (frame, motion): (&Frame, &Motion),
) {
    let slots = &board.slots[..board.slots.len().min(MILESTONE_SLOTS)];
    let (goals, now) = (&frame.marks.goals, frame.now);
    let lit = goals.lit(now);
    parts.panel(leaned(area, about));
    let u = area.h / height(board, goals, now);
    let icons = edges(area.min_x(), area.min_y(), area.max_x(), area.min_y() + ICONS_ROW * u);
    let icons = leaned(icons, about);
    for (i, slot) in slots.iter().enumerate() {
        let x = icons.min_x() + (0.4 * PAD * parts.scale()) + (i as f32 + 0.5) * CELL * u;
        let cell = Rect::new(x, icons.y, CELL * u, icons.h);
        let in_light = lit.is_some_and(|(at, _)| at == i);
        plate(parts, cell, (goals, i, now), in_light);
        icon(parts, cell, slot, (in_light, ICON * u, now));
        if slot.done {
            tick(parts, cell, u, stamp(goals.reached_age(i, now), motion));
        }
    }
    count(parts, icons, slots);
    let Some((slot, i, age)) = lit.and_then(|(i, age)| Some((slots.get(i)?, i, age))) else { return };
    let row = leaned(edges(area.min_x(), icons.max_y(), area.max_x(), area.max_y()), about);
    parts.dim(ramp(age, motion.fade_in), |parts| progress(parts, row, u, slot, (goals, i, now)));
}

/// What stands behind an icon: a plate for the one in the light, and the light of a value that rose or a milestone reached.
fn plate(parts: &mut Parts<'_>, cell: Rect, (goals, i, now): (&Goals, usize, f32), in_light: bool) {
    let mut shape = Shape::new();
    if in_light {
        shape = shape.slab(cell, parts.colour(keys::TEXT, PLATE));
    }
    let reached = goals.reached_age(i, now).map(|age| (keys::SUCCESS, age));
    let news = goals.news(i, now).map(|(age, _)| (keys::ACCENT, age));
    if let Some((key, age)) = reached.or(news) {
        let left = 1.0 - ramp(age, FLASH);
        shape = shape.slab(cell, parts.colour(key, 0.75 * left * left));
    }
    parts.shape(shape);
}

fn icon(parts: &mut Parts<'_>, cell: Rect, slot: &BoardSlot, (in_light, side, now): (bool, f32, f32)) {
    if slot.icon == 0 {
        return;
    }
    let share = match (slot.done, in_light) {
        (_, true) => LIT,
        (true, false) => DONE,
        (false, false) => OPEN,
    };
    let mut icon = Image::raw(slot.icon).with_tint(parts.colour(keys::TEXT, share)).with_z(DEFAULT_Z);
    icon.layout(&LayoutCx::new(&Skin::new(), now), Rect::new(cell.x, cell.y, side, side));
    parts.push(icon);
}

/// The size of a tick: it lands when its milestone is reached, and stands on the ones done before.
fn stamp(reached: Option<f32>, motion: &Motion) -> f32 {
    match reached.filter(|_| motion.pulse_moves) {
        Some(age) => 1.0 + 0.9 * (1.0 - ease_back(age, STAMP)),
        None => 1.0,
    }
}

/// The tick over the lower right of a done milestone's icon, `size` times its own size.
fn tick(parts: &mut Parts<'_>, cell: Rect, u: f32, size: f32) {
    let at = Vec2::new(cell.x + 0.24 * ICON * u, cell.y + 0.22 * ICON * u);
    let mark = Rect::new(at.x, at.y, TICK * u * size, TICK * u * size);
    let inks = [parts.colour(keys::INK, 1.0), parts.colour(keys::SUCCESS, 1.0)];
    parts.shape(Shape::new().upright().texture(art::CHECK_EDGE, mark, inks[0]).texture(art::CHECK, mark, inks[1]));
}

/// How many of the milestones are done, at the right of the icons.
fn count(parts: &mut Parts<'_>, row: Rect, slots: &[BoardSlot]) {
    let done = slots.iter().filter(|slot| slot.done).count();
    let part = |from: f32, to: f32| {
        let cell =
            edges(row.min_x(), row.min_y() + from * row.h, row.max_x() - PAD * parts.scale(), row.min_y() + to * row.h);
        leaned(cell, row.y)
    };
    let (figure, heading) = (part(0.08, 0.64), part(0.60, 0.94));
    parts.text(Label::stencil(format!("{done}/{}", slots.len()), COUNT).justify(right()), figure);
    let word = Label::heading(t!("hud-pursuit-goals-done").to_uppercase(), HEADING).colour(keys::TEXT_SECONDARY);
    parts.text(word.justify(right()), heading);
}

/// The milestone in the light: its name, `value/goal` or that it was reached, and the bar.
fn progress(parts: &mut Parts<'_>, row: Rect, u: f32, slot: &BoardSlot, (goals, i, now): (&Goals, usize, f32)) {
    let s = parts.scale();
    let bar = Rect::new(row.x, row.max_y() - BAR_UP * u, row.w - 2.0 * PAD * s, BAR * u);
    let line = leaned(edges(row.min_x() + PAD * s, row.min_y(), row.max_x() - PAD * s, bar.min_y() - 1.0 * u), row.y);
    let reached = goals.reached_age(i, now).is_some_and(|age| age < REACHED_SECS + 1.0);
    let taken = match reached {
        true => {
            let word = Label::stencil(t!("hud-pursuit-goal-reached").to_uppercase(), VALUE).colour(keys::SUCCESS);
            let word = parts.fitted(word, 0.55 * line.w);
            let taken = parts.width(&word);
            parts.text(word.justify(right()), line);
            taken
        }
        false => figures(parts, line, &milestone_progress(slot)),
    };
    if let Some(name) = slot.label.and_then(crate::i18n::game) {
        let name = Label::heading(name.to_uppercase(), NAME).colour(keys::TEXT_SECONDARY).justify(left());
        let name = parts.fitted(name, line.w - taken - 6.0 * s);
        parts.text(name, line);
    }
    let key = match reached {
        true => keys::SUCCESS,
        false => keys::ACCENT,
    };
    let full = share(slot, goals.news(i, now));
    let filled = Rect::new(bar.min_x() + bar.w * full / 2.0, bar.y, bar.w * full, bar.h);
    let ink = [parts.colour(keys::TEXT, TRACK), parts.colour(key, 1.0)];
    let bar = leaned(bar, row.y);
    parts.shape(Shape::new().slab(bar, ink[0]).slab(leaned(filled, row.y), ink[1]));
}

/// `value/goal` at the right of `line`, the goal smaller and quieter. Returns how wide it is.
fn figures(parts: &mut Parts<'_>, line: Rect, text: &str) -> f32 {
    let (value, goal) = text.split_once('/').unwrap_or((text, ""));
    let goal = parts
        .fitted(Label::stencil(format!("/{goal}"), GOAL).colour(keys::TEXT_SECONDARY).justify(right()), 0.36 * line.w);
    let after = parts.width(&goal);
    let value = parts.fitted(Label::stencil(value, VALUE).justify(right()), 0.36 * line.w);
    let taken = after + 1.5 * parts.scale() + parts.width(&value);
    parts.text(goal, line);
    parts.text(value, edges(line.min_x(), line.min_y(), line.max_x() - after - 1.5 * parts.scale(), line.max_y()));
    taken
}

/// How full the bar is: on its way from the old value to the new one just after a rise.
fn share(slot: &BoardSlot, news: Option<(f32, f32)>) -> f32 {
    let of = |value: f32| match slot.goal > 0.0 {
        true => (value / slot.goal).clamp(0.0, 1.0),
        false => 0.0,
    };
    let (from, to) = (news.map_or(slot.value, |(_, before)| before), slot.value);
    let run = news.map_or(1.0, |(age, _)| ease_out(age, RUN));
    of(from) + (of(to) - of(from)) * run
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::MilestoneDisplay;

    fn slot(value: f32) -> BoardSlot {
        let display = MilestoneDisplay::Number;
        BoardSlot { icon: 1, label: None, display, value, goal: 10.0, done: value >= 10.0 }
    }

    #[test]
    fn the_bar_runs_on_from_the_value_before() {
        assert_eq!(share(&slot(5.0), None), 0.5);
        assert_eq!(share(&slot(5.0), Some((0.0, 4.0))), 0.4);
        assert_eq!(share(&slot(5.0), Some((RUN, 4.0))), 0.5);
        assert_eq!(share(&slot(25.0), None), 1.0, "past the goal is full");
        assert_eq!(share(&BoardSlot { goal: 0.0, ..slot(1.0) }, None), 0.0);
    }

    #[test]
    fn with_every_milestone_done_only_the_icons_are_left() {
        let at = |values: &[f32]| {
            let board = MilestoneBoard { slots: values.iter().map(|&value| slot(value)).collect() };
            let mut goals = Goals::default();
            goals.update(Some(&board), 1.0);
            height(&board, &goals, 1.0)
        };
        assert_eq!([at(&[]), at(&[10.0]), at(&[10.0, 2.0])], [0.0, ICONS_ROW, ICONS_ROW + PROGRESS_ROW]);
    }

    #[test]
    fn a_tick_lands_only_when_its_milestone_is_reached_in_the_chase() {
        assert_eq!(stamp(None, &Motion::FULL), 1.0);
        assert!(stamp(Some(0.0), &Motion::FULL) > 1.5);
        assert_eq!(stamp(Some(0.0), &Motion::REDUCED), 1.0);
        assert!((stamp(Some(1.0), &Motion::FULL) - 1.0).abs() < 1e-5);
    }
}

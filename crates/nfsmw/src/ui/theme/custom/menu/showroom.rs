//! A car select in the Custom look (`MenuStyle::Showroom`): the car has the picture, and what is said about it stands
//! along the foot of the screen, the name large at the left and the bars at the right.
//!
//! Left and right step through the cars, so the arrows stand at the screen's sides and the name comes in from the side
//! the player went. Up and down step through the lists, so those stand under each other below the title. The bars run
//! from the last car's to this one's, which shows the difference without a word.

use blackbox_ui::Rect;
use glam::Vec2;

use super::bars::{BARS, PITCH};
use super::blacklist::status_text;
use super::dialog::{tape, wrap};
use super::layout::MenuFrame;
use super::{Align, Parts};
use crate::i18n::t;
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Shape, clear, deep, ease_back, ease_out};
use crate::ui::theme::custom::text::{Label, size};
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{CarCard, CarFact, HeatStep, MenuList, MenuValue, RivalStatus};

/// What a press lands on: the arrow to the car before, to the car after, and from [`FIRST_TAB`] the lists.
pub const BEFORE: usize = 0;
pub const AFTER: usize = 1;
pub const FIRST_TAB: usize = 2;

/// The lists: how wide and how far apart their rows are.
const TAB_WIDTH: f32 = 150.0;
const TAB_PITCH: f32 = 25.0;
const TAB_SIZE: f32 = 15.0;
/// The arrows at the screen's sides: their distance from the safe area's edge, their height on screen, how large they
/// are, and how far round one a click counts.
const ARROW_IN: f32 = 14.0;
const ARROW_Y: f32 = 34.0;
const ARROW: f32 = 34.0;
const ARROW_STROKE: f32 = 6.0;
const ARROW_REACH: f32 = 30.0;
/// How far an arrow jumps when it is pressed, and for how long.
const NUDGE: f32 = 9.0;
const NUDGE_SECS: f32 = 0.24;
/// The heights of the lines along the foot, above the hints: the facts' names and values, the car's name, the maker.
const FACT_UP: f32 = 48.0;
const FACT_DROP: f32 = 15.0;
const NAME_UP: f32 = 88.0;
const MAKER_UP: f32 = 121.0;
const LOCK_UP: f32 = 152.0;
const NAME_SIZE: f32 = 50.0;
const MAKER_SIZE: f32 = 13.0;
const VALUE_SIZE: f32 = 17.0;
const FACT_GAP: f32 = 26.0;
/// How far the name travels as it comes in, and how long it takes.
const TRAVEL: f32 = 46.0;
const COME_SECS: f32 = 0.20;
/// How wide the bars are.
const BARS_WIDTH: f32 = 236.0;
/// The shade along the foot and along the head.
const FOOT: f32 = 230.0;
const HEAD: f32 = 96.0;
/// The stamp on a car the police hold.
const STAMP_SIZE: f32 = 44.0;
const STAMP_SECS: f32 = 0.26;

/// The car a showroom shows and its name.
fn shown(list: &MenuList) -> Option<(&str, &CarCard)> {
    let entry = list.entries.first()?;
    match &entry.value {
        MenuValue::Car(card) => Some((entry.label.as_str(), card)),
        _ => None,
    }
}

/// What the clock of a showroom goes by: the list and the car, in one number.
pub(super) fn step_of(list: &MenuList) -> usize {
    shown(list).map_or(0, |(_, card)| card.tab * LISTS + card.place)
}

/// More cars than any list has.
const LISTS: usize = 10_000;

/// Which way the player went to get from the step `left` to the one shown: 1 forward, -1 back, 0 to another list.
/// Stepping past the end of a list goes on in the same direction.
fn way(left: Option<usize>, card: &CarCard) -> f32 {
    let Some(from) = left.filter(|left| left / LISTS == card.tab).map(|left| left % LISTS) else { return 0.0 };
    let forward = card.place > from;
    let round = card.count > 2 && card.place.abs_diff(from) == card.count - 1;
    match forward != round {
        true => 1.0,
        false => -1.0,
    }
}

/// The ratings the bars go to.
pub(super) fn ratings(list: &MenuList) -> [f32; 3] {
    shown(list).and_then(|(_, card)| card.ratings).unwrap_or_default().map(|rating| rating.clamp(0.0, 1.0))
}

/// The arrow to the car before (`way` -1) or after (1).
fn arrow(frame: &MenuFrame, way: f32) -> Vec2 {
    let s = frame.scale();
    Vec2::new(way * (frame.safe().w / 2.0 - ARROW_IN * s) + frame.safe().x, ARROW_Y * s)
}

/// The row of list `i`.
fn tab_rect(frame: &MenuFrame, i: usize) -> Rect {
    let s = frame.scale();
    let pitch = frame.sizing().units(TAB_PITCH);
    let width = TAB_WIDTH * s;
    Rect::new(frame.plate_left() + width / 2.0, frame.list_top() + pitch * (i as f32 + 0.5), width, pitch - 3.0 * s)
}

/// The part of a showroom under a point: [`BEFORE`], [`AFTER`] or a list.
pub fn row_at(point: Vec2, list: &MenuList, aspect: f32, text_size: f32) -> Option<usize> {
    let (_, card) = shown(list)?;
    let frame = MenuFrame::new(aspect, text_size);
    if let Some(tab) = (0..tabs(card)).find(|&i| tab_rect(&frame, i).contains(point.x, point.y)) {
        return Some(FIRST_TAB + tab);
    }
    let reach = ARROW_REACH * frame.scale();
    let on = |way: f32| (point - arrow(&frame, way)).abs().max_element() <= reach;
    match (card.count > 1, on(-1.0), on(1.0)) {
        (true, true, _) => Some(BEFORE),
        (true, _, true) => Some(AFTER),
        _ => None,
    }
}

/// How many lists there are to choose from. One is no choice.
fn tabs(card: &CarCard) -> usize {
    match card.tabs.len() {
        1 => 0,
        count => count,
    }
}

/// Where the selection's slab goes: the open list's row.
pub(super) fn tab_y(list: &MenuList, frame: &MenuFrame) -> Option<f32> {
    let (_, card) = shown(list)?;
    (card.tab < tabs(card)).then(|| tab_rect(frame, card.tab).y)
}

impl Parts<'_, '_> {
    /// The showroom, its bars at `bars` and the open list's slab at `tab_y`.
    pub(super) fn showroom(&mut self, list: &MenuList, bars: [f32; 3], tab_y: Option<f32>) {
        let Some((name, card)) = shown(list) else { return };
        let frame = self.frame();
        self.showroom_shade(tabs(card) > 0);
        self.heading(&list.title, frame.title_y());
        self.lists(card, tab_y);
        if let Some(race) = &card.race {
            self.race_shade();
            self.race(race);
        }
        match card.count {
            0 => self.nothing_here(&list.message),
            _ => {
                self.arrows(card);
                self.name(name, card);
                self.facts(card);
                self.bars(card, bars);
                self.stamp(card);
            }
        }
        self.footer(&list.hints);
    }

    /// The dark along the foot and the head, and beside the lists. The middle of the picture is left alone.
    fn showroom_shade(&mut self, lists: bool) {
        let frame = self.frame();
        let (s, window) = (frame.scale(), frame.window());
        let ink = self.colour(keys::INK, 1.0);
        let (left, right) = (window.min_x(), window.max_x());
        let foot = window.max_y() - FOOT * s;
        let middle = foot + 0.5 * FOOT * s;
        let mut shade = Shape::new()
            .upright()
            .down(edges(left, window.min_y(), right, window.min_y() + HEAD * s), fade(ink, 0.70), clear(ink))
            .down(edges(left, foot, right, middle), clear(ink), fade(ink, 0.62))
            .down(edges(left, middle, right, window.max_y()), fade(ink, 0.62), fade(ink, 0.95));
        if lists {
            let end = tab_rect(&frame, 0).max_x();
            shade = shade.across(edges(left, window.min_y(), end, foot), fade(ink, 0.42), clear(ink));
        }
        self.shape(shade);
    }

    /// The lists under the title, the open one on the slab.
    fn lists(&mut self, card: &CarCard, tab_y: Option<f32>) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        if let Some(y) = tab_y {
            // The menus' own slab lands and glints on every move, which here is every car.
            let row = Rect { y, ..tab_rect(&frame, card.tab) };
            let accent = self.colour(keys::ACCENT, ease_out(self.pace().open, 0.2));
            let lead = Rect::new(row.min_x() - 5.5 * s, y, 5.0 * s, row.h);
            self.shape(Shape::new().slab(lead, accent).shaded(row, [accent, deep(accent)]));
        }
        for (i, name) in card.tabs.iter().enumerate().take(tabs(card)) {
            let row = tab_rect(&frame, i);
            let come = self.arrived(i);
            let (colour, alpha) = match i == card.tab {
                true => (keys::ON_ACCENT, 1.0),
                false => (keys::TEXT, 0.78),
            };
            let label = Label::display(name.to_uppercase(), TAB_SIZE).colour(colour).opacity(alpha * come);
            let room = row.w - 2.0 * (frame.text_left() - row.min_x());
            self.text(label.fitted(room, sizing), (frame.text_left() - 14.0 * s * (1.0 - come), row.y), Align::Left);
        }
    }

    /// The arrows at the screen's sides. The one that was pressed jumps.
    fn arrows(&mut self, card: &CarCard) {
        if card.count < 2 {
            return;
        }
        let frame = self.frame();
        let s = frame.scale();
        let pace = self.pace();
        let went = way(pace.left, card);
        let push = 1.0 - ease_out(pace.moved, NUDGE_SECS);
        let come = ease_out(pace.open - 0.10, 0.25);
        let mut shape = Shape::new();
        for way in [-1.0_f32, 1.0] {
            let pressed = match way == went {
                true => push,
                false => 0.0,
            };
            let at = arrow(&frame, way);
            let x = at.x + way * (NUDGE * pressed - 16.0 * (1.0 - come)) * s;
            let colour = match pressed > 0.05 {
                true => self.colour(keys::ACCENT, come),
                false => self.colour(keys::TEXT, 0.80 * come),
            };
            let under = self.colour(keys::INK, 0.45 * come);
            shape = shape.chevron((x + 1.5 * s, at.y + 1.5 * s), ARROW * s, ARROW_STROKE * s, way, under).chevron(
                (x, at.y),
                ARROW * s,
                ARROW_STROKE * s,
                way,
                colour,
            );
        }
        self.shape(shape);
    }

    /// The car's place in its list, its maker and its name, and why it is locked.
    fn name(&mut self, name: &str, card: &CarCard) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let pace = self.pace();
        let come = ease_out(self.told("name", (name, card.locked.is_some())), COME_SECS);
        let maker_come = ease_out(self.told("maker", &card.maker), COME_SECS);
        let slide = |come: f32| way(pace.left, card) * TRAVEL * s * (1.0 - come);
        let line = |up: f32| frame.footer_y() - sizing.units(up);
        let left = frame.text_left();

        let x = left + self.place(card, (left, line(MAKER_UP)));
        let maker = Label::heading(card.maker.to_uppercase(), MAKER_SIZE).colour(keys::TEXT).opacity(0.85 * maker_come);
        self.text(maker, (x + slide(maker_come) * 0.4, line(MAKER_UP)), Align::Left);

        let room = frame.safe().max_x() - (BARS_WIDTH + 30.0) * s - left;
        let shown = match card.locked.is_some() {
            true => 0.55,
            false => 1.0,
        };
        let label = Label::stencil(name.to_uppercase(), NAME_SIZE).fitted(room, sizing).opacity(shown * come);
        self.text(label, (left + slide(come), line(NAME_UP)), Align::Left);
        if let Some(why) = &card.locked {
            let come = ease_out(self.told("lock", why), COME_SECS);
            self.lock(why, (left, line(LOCK_UP)), room, come);
        }
    }

    /// The car's place in its list, from `at` on. Returns the room it takes: none for a car that was drawn with a race.
    fn place(&mut self, card: &CarCard, at: (f32, f32)) -> f32 {
        if card.race.is_some() {
            return 0.0;
        }
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let place = Label::numeric(card.place.to_string(), MAKER_SIZE + 2.0).colour(keys::ACCENT);
        let of = Label::numeric(format!(" / {}", card.count), MAKER_SIZE + 2.0).colour(keys::TEXT_SECONDARY);
        let (width, of_width) = (place.width(sizing), of.width(sizing));
        self.text(place, at, Align::Left);
        self.text(of, (at.0 + width, at.1), Align::Left);
        width + of_width + 12.0 * s
    }

    /// The notice of a locked car with its left edge at `at`: the word on a slab, then what opens the car.
    fn lock(&mut self, why: &str, at: (f32, f32), room: f32, come: f32) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let word = Label::display(status_text(RivalStatus::Locked).to_uppercase(), 14.0).colour(keys::ON_ACCENT);
        let width = word.width(sizing) + 16.0 * s;
        let chip = Rect::new(at.0 + width / 2.0, at.1, width, sizing.units(19.0));
        let accent = self.colour(keys::ACCENT, come);
        self.shape(Shape::new().slab(chip, accent));
        self.text(word.opacity(come), (chip.x, chip.y), Align::Centre);
        let left = chip.max_x() + 12.0 * s;
        let lines = wrap(why, (at.0 + room - left).max(120.0 * s), sizing);
        let pitch = sizing.units(15.0);
        // More than one line grows upwards, away from the name.
        let top = at.1 - pitch * lines.len().saturating_sub(1) as f32;
        for (i, line) in lines.into_iter().enumerate() {
            let label = Label::label(line, 13.0).opacity(0.92 * come);
            self.text(label, (left, top + pitch * i as f32), Align::Left);
        }
    }

    /// The facts in a row under the name, then the impound strikes and the heat.
    fn facts(&mut self, card: &CarCard) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let come = ease_out(self.pace().open - 0.08, 0.25);
        let y = frame.footer_y() - sizing.units(FACT_UP);
        let drop = sizing.units(FACT_DROP);
        let mut x = self.fact_row(&card.facts, (frame.text_left(), y), come);
        if let Some((held, most)) = card.strikes {
            let named = self.fact_name(&t!("car-select-strikes"), (x, y), come);
            let pips = self.strikes(held, most, (x, y + drop));
            x += named.max(pips) + FACT_GAP * s;
        }
        if let Some(heat) = card.heat {
            self.fact_name(&t!("car-select-heat"), (x, y), come);
            let level = Label::numeric(format!("x{}", heat.level), VALUE_SIZE).opacity(come);
            let after = level.width(sizing) + 7.0 * s;
            self.text(level, (x, y + drop), Align::Left);
            let cell = (5.0 * s, 9.0 * s);
            let mut meter = Shape::new();
            for (i, step) in heat.steps.iter().enumerate() {
                let colour = match step {
                    HeatStep::Off => self.colour(keys::TEXT, 0.18),
                    HeatStep::Cooling => self.colour(keys::POLICE, 1.0),
                    HeatStep::On => self.colour(keys::ACCENT, 1.0),
                };
                let at = x + after + (i as f32 + 0.5) * (cell.0 + 1.5 * s);
                meter = meter.slab(Rect::new(at, y + drop, cell.0, cell.1), colour);
            }
            self.shape(meter);
        }
    }

    /// The `facts` beside each other from `at` on, each value under its name. Returns where the next would start.
    pub(super) fn fact_row(&mut self, facts: &[CarFact], at: (f32, f32), come: f32) -> f32 {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let mut x = at.0;
        for fact in facts {
            let colour = match fact.short {
                true => keys::DANGER,
                false => keys::TEXT,
            };
            let value = Label::numeric(fact.value.clone(), VALUE_SIZE).colour(colour).opacity(come);
            let width = value.width(sizing);
            self.text(value, (x, at.1 + sizing.units(FACT_DROP)), Align::Left);
            x += self.fact_name(&fact.name, (x, at.1), come).max(width) + FACT_GAP * s;
        }
        x
    }

    /// A fact's name in small capitals. Returns its width.
    fn fact_name(&mut self, name: &str, at: (f32, f32), come: f32) -> f32 {
        let label = Label::heading(name.trim_end_matches(':').to_uppercase(), size::HEADING).opacity(come);
        let width = label.width(self.frame().sizing());
        self.text(label, at, Align::Left);
        width
    }

    /// One mark per impound strike the car can take, lit for the ones it has. Returns the width of the row.
    fn strikes(&mut self, held: u8, most: u8, at: (f32, f32)) -> f32 {
        let s = self.frame().scale();
        let (lit, dim) = (self.colour(keys::DANGER, 1.0), self.colour(keys::TEXT, 0.18));
        let (wide, pitch) = (13.0 * s, 17.0 * s);
        let marks = (0..most).fold(Shape::new(), |marks, i| {
            let colour = match i < held {
                true => lit,
                false => dim,
            };
            marks.slab(Rect::new(at.0 + wide / 2.0 + f32::from(i) * pitch, at.1, wide, 9.0 * s), colour)
        });
        self.shape(marks);
        f32::from(most) * pitch
    }

    /// The bars at the right of the foot, and the car they are measured against.
    fn bars(&mut self, card: &CarCard, bars: [f32; 3]) {
        if card.ratings.is_none() {
            return;
        }
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let left = frame.safe().max_x() - BARS_WIDTH * s;
        let last = frame.footer_y() - sizing.units(FACT_UP - FACT_DROP);
        self.car_bars((left, last, BARS_WIDTH * s), bars, card.against.as_ref().map(|other| other.ratings));
        if let Some(other) = &card.against {
            let y = last - sizing.units(PITCH * BARS.len() as f32 + 5.0);
            let text = t!("car-select-against", car = other.name.clone());
            let line = Label::label(text, 11.0).colour(keys::TEXT_SECONDARY).fitted(BARS_WIDTH * s, sizing);
            self.text(line, (left, y), Align::Left);
        }
    }

    /// The stamp over a car the police hold. It comes down on the car as it is shown.
    fn stamp(&mut self, card: &CarCard) {
        if !card.impounded {
            return;
        }
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let pace = self.pace();
        let age = pace.moved.min(pace.open) - 0.16;
        if age <= 0.0 {
            return;
        }
        let large = 1.0 + 0.7 * (1.0 - ease_back(age, STAMP_SECS));
        let shown = ease_out(age, 0.12);
        let word = Label::stencil(t!("car-select-impounded").to_uppercase(), STAMP_SIZE * large);
        let width = word.width(sizing) + 44.0 * s * large;
        let height = sizing.units(STAMP_SIZE * large) + 12.0 * s;
        let plate = Rect::new(0.0, ARROW_Y * s, width, height);
        let (ink, red) = (self.colour(keys::INK, 0.80 * shown), self.colour(keys::DANGER, shown));
        self.shape(Shape::new().slab(plate, ink));
        for end in [plate.min_y() - 3.0 * s, plate.max_y() + 3.0 * s] {
            self.shape(tape(Rect::new(0.0, end, width, 6.0 * s), red, ink));
        }
        self.text(word.colour(keys::DANGER).opacity(shown), (plate.x, plate.y), Align::Centre);
    }

    /// What an empty list says, in the middle of the screen.
    fn nothing_here(&mut self, message: &str) {
        if message.is_empty() {
            return;
        }
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let lines = wrap(message, 330.0 * s, sizing);
        let pitch = sizing.units(18.0);
        let height = pitch * lines.len() as f32 + 34.0 * s;
        let ink = self.colour(keys::INK, 0.80);
        self.shape(Shape::new().slab(Rect::new(0.0, 0.0, 390.0 * s, height), ink));
        let top = -pitch * (lines.len().saturating_sub(1)) as f32 / 2.0;
        for (i, line) in lines.into_iter().enumerate() {
            self.text(Label::label(line, 13.0), (0.0, top + pitch * i as f32), Align::Centre);
        }
    }
}

#[cfg(test)]
#[path = "showroom_tests.rs"]
mod tests;

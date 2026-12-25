//! What a garage page has besides its rows (`MenuStyle::Shop`) or its colours (`MenuStyle::Palette`): the money at the
//! top right, what left and right step through over the rows, a mark at the end of a row the car has, the cart holds or
//! the career still locks, and a card about the selected part at the lower right, beside the car it is tried on.

use blackbox_ui::{DEFAULT_Z, Rect};
use glam::Vec2;

use super::bars::{BARS, PITCH};
use super::dialog::wrap;
use super::layout::MenuFrame;
use super::list::row_colour;
use super::{Align, Parts};
use crate::i18n::t;
use crate::ui::theme::custom::notify::icon::icon;
use crate::ui::theme::custom::shape::{Shape, ease_out};
use crate::ui::theme::custom::text::{Label, Sizing, size};
use crate::ui::theme::custom::tokens::keys;
use crate::ui::theme::{CarFact, MenuEntry, MenuList, MenuValue, PartCard, PartMark, PartRow};

/// What a press on the first of the filters lands on; the next ones follow. No page has this many rows.
pub const FIRST_FILTER: usize = 100_000;

/// The filters: their height above the rows, their text's size, the gap between two, and the chevrons beside them.
const FILTER_UP: f32 = 11.0;
const FILTER_SIZE: f32 = 13.0;
const FILTER_GAP: f32 = 16.0;
const FILTER_LEAD: f32 = 13.0;
const FILTER_REACH: f32 = 12.0;
/// What the count at the right of the filters needs.
const COUNT_ROOM: f32 = 48.0;
const CHEVRON: (f32, f32) = (8.0, 2.0);
/// A mark's side, its distance from the row's end, and the word before it.
const MARK: f32 = 13.0;
const MARK_IN: f32 = 18.0;
const NEW_SIZE: f32 = 10.0;
const ROW_PRICE: f32 = 14.0;
/// The money: how far below the safe area's top its names stand, its values' drop and size, and the gap between two.
const WALLET_IN: f32 = 6.0;
const WALLET_DROP: f32 = 17.0;
const WALLET_SIZE: f32 = 20.0;
const WALLET_GAP: f32 = 24.0;
/// The card: its width, the room inside it, its height above the hints, and the pitch and size of its parts.
const WIDTH: f32 = 262.0;
/// How long new words on the card take to come in.
const CARD_COME: f32 = 0.20;
const PAD: f32 = 14.0;
const CARD_UP: f32 = 24.0;
const HEAD: f32 = 25.0;
const NAME_SIZE: f32 = 20.0;
const LINE_PITCH: f32 = 16.0;
const LINE_SIZE: f32 = 13.0;
const PRICE: f32 = 32.0;
const PRICE_SIZE: f32 = 18.0;
const PART_GAP: f32 = 7.0;

/// What the page says about its selected row.
pub(super) fn card(list: &MenuList) -> Option<&PartCard> {
    match &list.entries.get(list.selected)?.value {
        MenuValue::Part(row) => row.card.as_deref(),
        _ => None,
    }
}

/// The ratings the bars go to.
pub(super) fn ratings(list: &MenuList) -> [f32; 3] {
    card(list).and_then(|card| card.ratings).unwrap_or_default().map(|rating| rating.clamp(0.0, 1.0))
}

/// Where each shown filter stands: its number, its left edge and its width. Filters that do not fit over the rows leave
/// only the open one, between the chevrons that go to the others.
fn filter_places(card: &PartCard, frame: &MenuFrame) -> Vec<(usize, f32, f32)> {
    let s = frame.scale();
    let start = frame.text_left() + FILTER_LEAD * s;
    let mut x = start;
    let place = |(i, name): (usize, &String)| {
        let width = filter_label(name).width(frame.sizing());
        let at = (i, x, width);
        x += width + FILTER_GAP * s;
        at
    };
    let places: Vec<_> = card.filters.iter().enumerate().map(place).collect();
    let end = places.last().map_or(start, |(_, x, width)| x + width);
    match end > frame.row_right(false) - COUNT_ROOM * s {
        true => places.into_iter().filter(|(i, ..)| *i == card.filter).map(|(i, _, width)| (i, start, width)).collect(),
        false => places,
    }
}

fn filter_label(name: &str) -> Label {
    Label::display(name.to_uppercase(), FILTER_SIZE)
}

fn filter_y(frame: &MenuFrame) -> f32 {
    frame.list_top() - frame.sizing().units(FILTER_UP)
}

/// The filter under a point, as [`FIRST_FILTER`] and on.
pub fn filter_at(point: Vec2, list: &MenuList, aspect: f32, text_size: f32) -> Option<usize> {
    let card = card(list)?;
    let frame = MenuFrame::new(aspect, text_size);
    let gap = FILTER_GAP / 2.0 * frame.scale();
    if (point.y - filter_y(&frame)).abs() > frame.sizing().units(FILTER_REACH) {
        return None;
    }
    let over = |(_, x, width): &(usize, f32, f32)| (x - gap..x + width + gap).contains(&point.x);
    filter_places(card, &frame).into_iter().find(over).map(|(i, ..)| FIRST_FILTER + i)
}

/// How wide [`Parts::fact_column`] sets `fact` with its value `tall`.
pub(super) fn fact_width(fact: &CarFact, tall: f32, sizing: Sizing) -> f32 {
    let name = Label::heading(fact.name.trim_end_matches(':').to_uppercase(), size::HEADING);
    name.width(sizing).max(Label::numeric(fact.value.clone(), tall).width(sizing))
}

/// The room the end of a row keeps for its marks.
pub(super) fn mark_room(entry: &MenuEntry, sizing: Sizing, s: f32) -> f32 {
    let MenuValue::Part(row) = &entry.value else { return 0.0 };
    let mark = match row.mark {
        PartMark::None | PartMark::Turning => 0.0,
        _ => MARK_IN * s,
    };
    let new = match row.new {
        true => new_label().width(sizing) + 8.0 * s,
        false => 0.0,
    };
    let price = match row.price.is_empty() {
        true => 0.0,
        false => price_label(row).width(sizing) + 10.0 * s,
    };
    mark + new + price
}

fn price_label(row: &PartRow) -> Label {
    Label::numeric(row.price.clone(), ROW_PRICE)
}

fn new_label() -> Label {
    Label::heading(t!("garage-new").to_uppercase(), NEW_SIZE)
}

/// Whether the page sells: its rows then stand on slats, like the rows of a settings page.
pub(super) fn sells(list: &MenuList) -> bool {
    list.entries.iter().any(|entry| matches!(&entry.value, MenuValue::Part(row) if row.part))
}

/// The word and the pictogram of a mark.
fn told(mark: PartMark) -> Option<(String, &'static str)> {
    match mark {
        PartMark::None | PartMark::Turning => None,
        PartMark::Installed => Some((t!("garage-installed"), "checkpoint")),
        PartMark::InCart => Some((t!("garage-in-cart"), "cart")),
        PartMark::Locked => Some((t!("garage-locked"), "locked")),
        PartMark::Won => Some((t!("menus-won"), "checkpoint")),
        PartMark::Done => Some((t!("career-sheet-complete"), "checkpoint")),
    }
}

impl Parts<'_, '_> {
    /// The mark at the end of the row at `y`, and the word on a new one.
    pub(super) fn part_mark(&mut self, entry: &MenuEntry, row: &PartRow, selected: bool, y: f32, come: f32) {
        let frame = self.frame();
        let s = frame.scale();
        let mut right = frame.row_right(false) - 10.0 * s;
        let (own, alpha) = row_colour(entry, selected);
        if let Some((_, pictogram)) = told(row.mark) {
            let side = MARK * s;
            let key = match (selected, row.mark) {
                (false, PartMark::Installed | PartMark::Won | PartMark::Done) => keys::SUCCESS,
                (false, PartMark::InCart) => keys::ACCENT,
                _ => own,
            };
            let colour = self.colour(key, alpha * come);
            self.add(icon(pictogram, Rect::new(right - side / 2.0, y, side, side), colour, DEFAULT_Z));
            right -= MARK_IN * s;
        }
        if !row.price.is_empty() {
            self.text(price_label(row).colour(own).opacity(alpha * come), (right, y), Align::Right);
        }
        if !row.new {
            return;
        }
        let key = match selected {
            true => own,
            false => keys::ACCENT,
        };
        self.text(new_label().colour(key).opacity(come), (right, y), Align::Right);
    }

    /// Everything of a garage page but its rows, the card's bars at `bars`.
    pub(super) fn shop(&mut self, list: &MenuList, bars: [f32; 3]) {
        let Some(card) = card(list) else { return };
        self.filters(card);
        self.wallet(&card.wallet);
        if card.name.is_empty() {
            return;
        }
        let row = match &list.entries[list.selected].value {
            MenuValue::Part(row) => row.clone(),
            _ => PartRow::default(),
        };
        self.part_card(card, &row, bars);
    }

    /// What left and right step through, the open one in the accent between two chevrons.
    pub(super) fn filters(&mut self, card: &PartCard) {
        let frame = self.frame();
        let s = frame.scale();
        let places = filter_places(card, &frame);
        let Some((_, last, width)) = places.last().copied() else { return };
        let come = ease_out(self.pace().open - 0.05, 0.22);
        let y = filter_y(&frame);
        let accent = self.colour(keys::ACCENT, come);
        let mut shape = Shape::new();
        for (x, way) in [(frame.text_left() + 3.0 * s, -1.0), (last + width + 10.0 * s, 1.0)] {
            shape = shape.chevron((x, y), CHEVRON.0 * s, CHEVRON.1 * s, way, accent);
        }
        for (i, x, width) in places {
            let name = &card.filters[i];
            let open = i == card.filter;
            let (key, alpha) = match open {
                true => (keys::ACCENT, 1.0),
                false => (keys::TEXT, 0.62),
            };
            if open && card.filters.len() > 1 {
                let line = Rect::new(x + width / 2.0, y + 8.5 * s, width, 1.6 * s);
                shape = shape.slab(line, accent);
            }
            self.text(filter_label(name).colour(key).opacity(alpha * come), (x, y), Align::Left);
        }
        self.shape(shape);
    }

    /// The money at the top right, the last fact at the edge.
    pub(super) fn wallet(&mut self, facts: &[CarFact]) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let come = ease_out(self.pace().open - 0.06, 0.24);
        let y = frame.safe().min_y() + sizing.units(WALLET_IN);
        let mut right = frame.safe().max_x();
        for fact in facts.iter().rev() {
            right -= self.fact_column(fact, (right, y), (WALLET_DROP, WALLET_SIZE), come) + WALLET_GAP * s;
        }
    }

    /// A fact as two lines that end at `right`: its name, and its value `drop` below it. Returns how wide it is.
    pub(super) fn fact_column(
        &mut self,
        fact: &CarFact,
        (right, y): (f32, f32),
        (drop, tall): (f32, f32),
        come: f32,
    ) -> f32 {
        let sizing = self.frame().sizing();
        let key = match fact.short {
            true => keys::DANGER,
            false => keys::TEXT,
        };
        let name = Label::heading(fact.name.trim_end_matches(':').to_uppercase(), size::HEADING).opacity(come);
        let value = Label::numeric(fact.value.clone(), tall).colour(key).opacity(come);
        let width = name.width(sizing).max(value.width(sizing));
        self.text(name, (right, y), Align::Right);
        self.text(value, (right, y + sizing.units(drop)), Align::Right);
        width
    }

    /// The card about the selected part: its name and mark, why it cannot be had, what is known of it, the bars with it
    /// fitted and its price. It stands on the hints and grows upwards.
    fn part_card(&mut self, card: &PartCard, row: &PartRow, bars: [f32; 3]) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let come = ease_out(self.told("name", (&card.name, row.mark)), CARD_COME);
        let lines_come = ease_out(self.told("lines", (&card.refusal, &card.lines)), CARD_COME);
        let price_come = ease_out(self.told("price", &card.price), CARD_COME);
        let width = WIDTH * s;
        let (pad, gap) = (PAD * s, sizing.units(PART_GAP));
        let inner = width - 2.0 * pad;
        let refusal = card.refusal.as_deref().map(|why| wrap(why, inner, sizing)).unwrap_or_default();
        let lines: Vec<String> = card.lines.iter().flat_map(|line| wrap(line, inner, sizing)).collect();
        let pitch = sizing.units(LINE_PITCH);
        let block = |count: usize| match count {
            0 => 0.0,
            count => count as f32 * pitch + gap,
        };
        let bars_height = match card.ratings {
            Some(_) => sizing.units(PITCH) * BARS.len() as f32,
            None => 0.0,
        };
        let price_height = match card.price.is_empty() {
            true => 0.0,
            false => sizing.units(PRICE) + gap,
        };
        let head = sizing.units(HEAD);
        let height = 2.0 * pad + head + block(refusal.len()) + block(lines.len()) + bars_height + price_height;
        let bottom = frame.footer_y() - sizing.units(CARD_UP);
        let right = frame.safe().max_x();
        let (left, top) = (right - width, bottom - height);
        let (ink, accent) = (self.colour(keys::INK, 0.80), self.colour(keys::ACCENT, 1.0));
        let plate = Rect::new(left + width / 2.0, top + height / 2.0, width, height);
        let rule = Rect::new(left + 17.0 * s, top, 34.0 * s, 2.5 * s);
        self.shape(Shape::new().upright().slab(plate, ink).slab(rule, accent));

        let inside = left + pad;
        let mut y = top + pad;
        let word = self.mark_word(row.mark, (right - pad, y + head * 0.4), come);
        let name = Label::display(card.name.to_uppercase(), NAME_SIZE).fitted(inner - word, sizing).opacity(come);
        self.text(name, (inside, y + head * 0.4), Align::Left);
        y += head;
        for (text, key) in [(refusal, keys::DANGER), (lines, keys::TEXT)] {
            let count = text.len();
            for (i, line) in text.into_iter().enumerate() {
                let label = Label::label(line, LINE_SIZE).colour(key).opacity(0.86 * lines_come);
                self.text(label, (inside, y + (i as f32 + 0.5) * pitch), Align::Left);
            }
            y += block(count);
        }
        if card.ratings.is_some() {
            self.car_bars((inside, y + bars_height - sizing.units(6.0), inner), bars, card.installed);
            y += bars_height;
        }
        y += gap + sizing.units(5.0);
        let mut edge = right - pad;
        for fact in card.price.iter().rev() {
            edge -= self.fact_column(fact, (edge, y), (15.0, PRICE_SIZE), price_come) + 20.0 * s;
        }
    }

    /// The word of `mark` with its right end at `at`. Returns the room it takes from the name beside it.
    pub(super) fn mark_word(&mut self, mark: PartMark, at: (f32, f32), come: f32) -> f32 {
        let Some((word, _)) = told(mark) else { return 0.0 };
        let (ground, text) = match mark {
            PartMark::Installed | PartMark::Won | PartMark::Done => ((keys::SUCCESS, 0.92), keys::ON_ACCENT),
            PartMark::Locked => ((keys::TEXT, 0.20), keys::TEXT),
            _ => ((keys::ACCENT, 1.0), keys::ON_ACCENT),
        };
        self.chip(word, ground, text, at, come)
    }

    /// `word` in the colour `text` on a small slab of `ground` (a colour and its alpha), its right end at `at`. Returns
    /// the room it takes from what stands beside it.
    pub(super) fn chip(
        &mut self,
        word: String,
        ground: (&str, f32),
        text: &'static str,
        at: (f32, f32),
        come: f32,
    ) -> f32 {
        let (s, sizing) = (self.frame().scale(), self.frame().sizing());
        let label = Label::display(word.to_uppercase(), 11.0);
        let width = label.width(sizing) + 12.0 * s;
        let chip = Rect::new(at.0 - width / 2.0, at.1, width, sizing.units(16.0));
        let ground = self.colour(ground.0, ground.1 * come);
        self.shape(Shape::new().slab(chip, ground));
        self.text(label.colour(text).opacity(come), (chip.x, chip.y), Align::Centre);
        width + 10.0 * s
    }
}

#[cfg(test)]
#[path = "shop_tests.rs"]
mod tests;

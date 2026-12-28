//! A page of the garage beside the car (`MenuStyle::Shop`, `MenuStyle::Palette`). The car is what the page is about, so
//! everything else is small: rows as wide as their longest name with no ground of their own, a shade only behind them,
//! and what is known of the selected part in the corner under the money, clear of the car. The corner says only what the
//! row does not: the price and what the old part brings back, why it is locked, and how the car's bars change.

use blackbox_ui::{DEFAULT_Z, Rect};

use super::bars::{self, BARS};
use super::dialog::wrap;
use super::layout::{self, MenuFrame};
use super::list::{self as rows, row_colour};
use super::shade::Kind;
use super::shop::{self, WALLET_BOTTOM};
use super::{Align, Parts, picture, report, showroom, tabs};
use crate::i18n::t;
use crate::ui::theme::custom::notify::icon::icon;
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Shape, clear, ease_out};
use crate::ui::theme::custom::text::{Label, Sizing};
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{MenuEntry, MenuList, MenuStyle, MenuValue, PartCard, PartMark, PartRow};

/// The least and the most a row may be wide, and the room after its last word.
const NARROWEST: f32 = 104.0;
const WIDEST: f32 = 228.0;
const ROW_END: f32 = 12.0;
/// A row's text, and how far the selected one steps right of the others.
const ROW: f32 = 14.5;
const STEP: f32 = 4.0;
const IDLE: f32 = 0.94;
/// The mark after a row's name: the gap before it, its side, the gap to its word and the word's size; a price's size.
const MARK_GAP: f32 = 9.0;
const MARK: f32 = 9.5;
const WORD_GAP: f32 = 4.0;
const WORD: f32 = 9.0;
const ROW_PRICE: f32 = 13.0;
/// The count under a list that scrolls.
const COUNT_DOWN: f32 = 11.0;
const COUNT: f32 = 11.0;
/// The shade behind the rows: its alpha, how far past them it goes, and the shades along the head and the foot.
const SHADE: f32 = 0.42;
const SHADE_PAST: f32 = 46.0;
const HEAD: (f32, f32) = (74.0, 0.46);
const FOOT: (f32, f32) = (58.0, 0.66);
/// The corner: how wide its text runs, the gap under the money and between two blocks, and its sizes.
const WIDTH: f32 = 168.0;
const GAP: f32 = 9.0;
const NAME: f32 = 16.0;
const LINE: f32 = 12.0;
const LINE_PITCH: f32 = 14.0;
const PRICE: f32 = 16.0;
const PRICE_DROP: f32 = 14.0;
const PRICE_GAP: f32 = 16.0;
const BARS_WIDTH: f32 = 128.0;
/// The shade behind the bars and the words: its alpha, how far left of them it starts, how far below them it ends, and how
/// far behind them it lies.
const CORNER_SHADE: (f32, f32, f32) = (0.62, 84.0, 46.0);
const BEHIND: f32 = 0.5;
/// How long new words in the corner take to come in.
const COME: f32 = 0.16;

/// The frame of `list`: a page of the garage has small rows that end where their longest name does, and a page whose tabs
/// are not over rows says how much room there is for them. The hints of a photo stay inside its line.
pub fn frame_of(list: &MenuList, aspect: f32, text_size: f32) -> MenuFrame {
    let frame = MenuFrame::new(aspect, text_size);
    match list.style {
        MenuStyle::Shop | MenuStyle::Palette => frame.compact(rows_width(list, &frame), tabs::shown(&list.hints)),
        MenuStyle::Showroom => frame.with_tabs_width(showroom::TABS_WIDTH),
        MenuStyle::Report => frame.with_tabs_width(report::WIDTH),
        MenuStyle::Photo => frame.with_inner_foot(),
        _ => frame,
    }
}

/// How wide the plate of the widest row is.
fn rows_width(list: &MenuList, frame: &MenuFrame) -> f32 {
    let (s, sizing) = (frame.scale(), frame.sizing());
    let before = frame.text_left() - frame.plate_left() + picture::shift(list, s * layout::SMALL) + STEP * s;
    let wide = |entry| row_label(entry).width(sizing) + room_after(entry, sizing, s);
    let widest = list.entries.iter().map(wide).fold(0.0, f32::max);
    (before + widest + ROW_END * s).clamp(NARROWEST * s, WIDEST * s)
}

fn row_label(entry: &MenuEntry) -> Label {
    Label::display(entry.label.to_uppercase(), ROW)
}

fn word_label(word: &str) -> Label {
    Label::heading(word.to_uppercase(), WORD)
}

fn price_label(row: &PartRow) -> Label {
    Label::numeric(row.price.clone(), ROW_PRICE)
}

/// The pictogram after a row's name and the word after that: a padlock says enough by itself.
fn mark_of(mark: PartMark) -> Option<(&'static str, String)> {
    let (word, pictogram) = shop::told(mark)?;
    match mark {
        PartMark::Locked => Some((pictogram, String::new())),
        _ => Some((pictogram, word)),
    }
}

/// The room a row keeps after its name for its marks and its price.
fn room_after(entry: &MenuEntry, sizing: Sizing, s: f32) -> f32 {
    let MenuValue::Part(row) = &entry.value else { return 0.0 };
    let word = |word: &str| match word.is_empty() {
        true => 0.0,
        false => WORD_GAP * s + word_label(word).width(sizing),
    };
    let mark = mark_of(row.mark).map_or(0.0, |(_, told)| (MARK_GAP + MARK) * s + word(&told));
    let new = match row.new {
        true => MARK_GAP * s + word_label(&t!("garage-new")).width(sizing),
        false => 0.0,
    };
    let price = match row.price.is_empty() {
        true => 0.0,
        false => 2.0 * MARK_GAP * s + price_label(row).width(sizing),
    };
    mark + new + price
}

impl Parts<'_, '_> {
    /// The rows of a garage page under its title and its tabs, the selection's slab at `plate_y`.
    pub(super) fn garage(&mut self, list: &MenuList, plate_y: Option<f32>) {
        let frame = self.frame();
        let count = list.entries.len();
        let first = layout::first_shown(list.first, count);
        let shown = layout::shown(count - first);
        self.garage_head(list);
        if let Some(row) = self.pace().left.and_then(|row| row.checked_sub(first)).filter(|row| *row < shown) {
            self.afterglow(frame.row_rect(frame.row_y(row), false));
        }
        if let Some(y) = plate_y {
            self.selection(frame.row_rect(y, false));
        }
        for (i, entry) in list.entries.iter().skip(first).take(shown).enumerate() {
            self.garage_row(list, entry, (first + i, i));
        }
        self.scroll_track((first, shown, count), false);
        if count > shown {
            let y = frame.row_rect(frame.row_y(shown - 1), false).max_y() + frame.sizing().units(COUNT_DOWN);
            let place = Label::numeric(format!("{} / {count}", list.selected + 1), COUNT).opacity(0.8);
            self.lettered(place, (frame.text_left(), y), Align::Left);
        }
        self.description(list, false);
        self.footer(&list.hints);
    }

    /// What stands over the rows, or over the colours of a palette: the shade, the title and the tabs.
    pub(super) fn garage_head(&mut self, list: &MenuList) {
        let frame = self.frame();
        self.garage_shade(frame.row_right(false));
        self.heading(&list.title, frame.title_y());
        self.tabs(&list.hints);
    }

    /// One entry: row `index` of the list, drawn as the `i`th shown one. The words of a row that is not selected stand on
    /// the picture with no ground of their own.
    fn garage_row(&mut self, list: &MenuList, entry: &MenuEntry, (index, i): (usize, usize)) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let selected = index == list.selected;
        let (y, come) = (frame.row_y(i), self.arrived(i));
        if !entry.flags.highlightable {
            self.section(&entry.label, y, false, come);
            return;
        }
        let lit = self.on_slab(y);
        let (colour, alpha) = match row_colour(entry, lit) {
            (colour, _) if entry.enabled && !lit => (colour, IDLE),
            told => told,
        };
        let step = match selected {
            true => STEP * s * ease_out(self.pace().moved, 0.12),
            false => 0.0,
        };
        let mut x = frame.text_left() + step - 24.0 * s * (1.0 - come);
        let pictures = picture::shift(list, s * layout::SMALL);
        if pictures > 0.0 {
            self.picture(entry, lit, (x, y), come);
            x += pictures;
        }
        let end = frame.row_right(false) - (ROW_END - STEP) * s;
        let room = (end - x - room_after(entry, sizing, s)).max(0.0);
        let label = row_label(entry).fitted(room, sizing).colour(colour).opacity(alpha * come);
        let after = x + label.width(sizing);
        self.row_words(label, (x, y), Align::Left, lit);
        let MenuValue::Part(row) = &entry.value else { return };
        self.garage_marks(row, lit, (after, y), come);
        if !row.price.is_empty() {
            let price = price_label(row).colour(colour).opacity(alpha * come);
            self.row_words(price, (end, y), Align::Right, lit);
        }
    }

    /// Words of a row: on the slab as they are, on the picture with a dark edge.
    fn row_words(&mut self, label: Label, at: (f32, f32), align: Align, selected: bool) {
        match selected {
            true => self.text(label, at, align),
            false => self.lettered(label, at, align),
        }
    }

    /// The marks of a row right after its name, which ends at `x`.
    fn garage_marks(&mut self, row: &PartRow, selected: bool, (x, y): (f32, f32), come: f32) {
        let s = self.frame().scale();
        let mut x = x + MARK_GAP * s;
        if let Some((pictogram, word)) = mark_of(row.mark) {
            let key = match (selected, row.mark) {
                (true, _) => keys::ON_ACCENT,
                (false, PartMark::InCart) => keys::ACCENT,
                (false, PartMark::Locked) => keys::TEXT,
                (false, _) => keys::SUCCESS,
            };
            let side = MARK * s;
            let at = Rect::new(x + side / 2.0, y, side, side);
            if !selected {
                let under = Rect { x: at.x + 0.7 * s, y: at.y + 0.7 * s, ..at };
                self.add(icon(pictogram, under, self.colour(keys::INK, 0.7 * come), DEFAULT_Z));
            }
            self.add(icon(pictogram, at, self.colour(key, 0.95 * come), DEFAULT_Z));
            x += side;
            if !word.is_empty() {
                x += WORD_GAP * s;
                let word = word_label(&word).colour(key).opacity(0.95 * come);
                let wide = word.width(self.frame().sizing());
                self.row_words(word, (x, y), Align::Left, selected);
                x += wide;
            }
            x += MARK_GAP * s;
        }
        if row.new {
            let key = match selected {
                true => keys::ON_ACCENT,
                false => keys::ACCENT,
            };
            self.row_words(word_label(&t!("garage-new")).colour(key).opacity(come), (x, y), Align::Left, selected);
        }
    }

    /// The shade of a garage page, whose rows end at `right`.
    pub(super) fn garage_shade(&mut self, right: f32) {
        let frame = self.frame();
        let (s, window) = (frame.scale(), frame.window());
        let ink = self.colour(keys::INK, 1.0);
        let (left, top, far, bottom) = (window.min_x(), window.min_y(), window.max_x(), window.max_y());
        let [strength, right, ..] = self.shade(Kind::Garage, [right, 0.0, 0.0, 0.0]);
        let (dark, open) = (fade(ink, SHADE), right + SHADE_PAST * s);
        let middle = left + 0.55 * (open - left);
        let shade = Shape::new()
            .upright()
            .down(edges(left, top, far, top + HEAD.0 * s), fade(ink, HEAD.1), clear(ink))
            .down(edges(left, bottom - FOOT.0 * s, far, bottom), clear(ink), fade(ink, FOOT.1))
            .across(edges(left, top, middle, bottom), dark, fade(dark, 0.72))
            .across(edges(middle, top, open, bottom), fade(dark, 0.72), clear(ink));
        self.shape(shade.named(Kind::Garage.name(), strength));
    }

    /// The money, and under it what is known of the selected part, its bars at `bars`.
    pub(super) fn corner(&mut self, list: &MenuList, bars: [f32; 3]) {
        let Some(card) = shop::card(list) else { return };
        self.wallet(&card.wallet);
        let frame = self.frame();
        let sizing = frame.sizing();
        let gap = sizing.units(GAP);
        let mut y = frame.safe().min_y() + gap;
        if !card.wallet.is_empty() {
            y += sizing.units(WALLET_BOTTOM);
        }
        for block in [Self::corner_name, Self::corner_price, Self::corner_words] {
            let height = block(self, list, card, y);
            if height > 0.0 {
                y += height + gap;
            }
        }
        let (right, width) = (frame.safe().max_x(), BARS_WIDTH * frame.scale());
        let last = y + sizing.units(bars::SMALL.name_up + bars::SMALL.pitch * (BARS.len() - 1) as f32 + 4.0);
        let words = card.refusal.is_some() || !card.lines.is_empty();
        match (words, card.ratings.is_some()) {
            (true, true) => self.behind_corner(right - WIDTH * frame.scale(), last),
            (true, false) => self.behind_corner(right - WIDTH * frame.scale(), y - gap),
            (false, true) => self.behind_corner(right - width, last),
            (false, false) => {}
        }
        if card.ratings.is_some() {
            self.car_bars((right - width, last, width), bars, card.installed, bars::SMALL);
        }
    }

    /// The soft shade behind what stands in the corner from `left` on, the last of it at `last`: the sky over a garage and
    /// its floor can be as bright as the words. It has no edge of its own.
    fn behind_corner(&mut self, left: f32, last: f32) {
        let frame = self.frame();
        let (s, window) = (frame.scale(), frame.window());
        let ink = self.colour(keys::INK, CORNER_SHADE.0);
        let none = clear(ink);
        let (open, top, far) = (left - CORNER_SHADE.1 * s, window.min_y(), window.max_x());
        let bottom = last + CORNER_SHADE.2 * s;
        // The corners of a blend: top left, top right, bottom right, bottom left.
        let shade = Shape::new()
            .upright()
            .at_depth(DEFAULT_Z + BEHIND)
            .across(edges(open, top, left, last), none, ink)
            .across(edges(left, top, far, last), ink, ink)
            .blend(edges(open, last, left, bottom), [none, ink, none, none])
            .down(edges(left, last, far, bottom), ink, none);
        self.shape(shade);
    }

    /// The name, where the row does not say it: a colour's, or the car's. A colour has no row to say that it is new, so
    /// that word stands before its name.
    fn corner_name(&mut self, list: &MenuList, card: &PartCard, y: f32) -> f32 {
        let entry = &list.entries[list.selected];
        let row = &entry.label;
        if card.name.is_empty() || row.to_lowercase().ends_with(&card.name.to_lowercase()) {
            return 0.0;
        }
        let frame = self.frame();
        let sizing = frame.sizing();
        let height = sizing.units(NAME);
        let come = ease_out(self.told("name", &card.name), COME);
        let name = Label::display(card.name.to_uppercase(), NAME).fitted(WIDTH * frame.scale(), sizing).opacity(come);
        let (right, middle) = (frame.safe().max_x(), y + height / 2.0);
        let wide = name.width(sizing);
        self.lettered(name, (right, middle), Align::Right);
        if row.is_empty() && matches!(&entry.value, MenuValue::Part(part) if part.new) {
            let new = word_label(&t!("garage-new")).colour(keys::ACCENT).opacity(come);
            self.lettered(new, (right - wide - MARK_GAP * frame.scale(), middle), Align::Right);
        }
        height
    }

    /// The price, and what the old part brings back.
    fn corner_price(&mut self, _: &MenuList, card: &PartCard, y: f32) -> f32 {
        if card.price.is_empty() {
            return 0.0;
        }
        let frame = self.frame();
        let sizing = frame.sizing();
        let come = ease_out(self.told("price", &card.price), COME);
        let mut right = frame.safe().max_x();
        for fact in card.price.iter().rev() {
            let taken = self.fact_column(fact, (right, y + sizing.units(5.0)), (PRICE_DROP, PRICE), come);
            right -= taken + PRICE_GAP * frame.scale();
        }
        sizing.units(5.0 + PRICE_DROP + PRICE / 2.0)
    }

    /// Why it cannot be had, and what else is known of it.
    fn corner_words(&mut self, _: &MenuList, card: &PartCard, y: f32) -> f32 {
        let frame = self.frame();
        let (sizing, pitch) = (frame.sizing(), frame.sizing().units(LINE_PITCH));
        // The words are measured at the size of the other pages' lines.
        let room = WIDTH * frame.scale() * rows::DESCRIPTION / LINE;
        let why = card
            .refusal
            .iter()
            .flat_map(|why| wrap(&why.replace(['^', '\n'], " "), room, sizing))
            .map(|line| (line, keys::DANGER));
        let known = card.lines.iter().flat_map(|line| wrap(line, room, sizing)).map(|line| (line, keys::TEXT));
        let lines: Vec<_> = why.chain(known).collect();
        let come = ease_out(self.told("lines", (&card.refusal, &card.lines)), COME);
        let height = lines.len() as f32 * pitch;
        for (i, (line, key)) in lines.into_iter().enumerate() {
            let label = Label::label(line, LINE).colour(key).opacity(0.92 * come);
            self.lettered(label, (frame.safe().max_x(), y + (i as f32 + 0.5) * pitch), Align::Right);
        }
        height
    }

    /// Text that stands on the picture itself, with a dark edge that keeps it readable over a bright car.
    pub(super) fn lettered(&mut self, label: Label, (x, y): (f32, f32), align: Align) {
        let s = self.frame().scale();
        for (dx, dy, alpha) in [(0.9, 0.9, 0.75), (-0.5, 0.4, 0.45), (0.3, -0.6, 0.45)] {
            let under = label.clone().colour(keys::INK).faded(alpha);
            self.text(under, (x + dx * s, y + dy * s), align);
        }
        self.text(label, (x, y), align);
    }
}

#[cfg(test)]
#[path = "garage_tests.rs"]
mod tests;

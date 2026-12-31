//! A menu as a list down the left of the content box, on the shade and under the title of `backdrop.rs`: the rows, a
//! scroll track when the list is longer than a screenful, what the page says about the selected row, and the footer's
//! hints.
//!
//! A row is its label in capitals. In a menu of places to go it is set large in the display face; on a settings page it
//! is set in the label face on a dark slat, with its value in a window at the right. The selected row is on the accent
//! slab, and a row is in the colour that reads on it while the slab is under it; a disabled row is dimmed. A list whose entries have pictures draws each one
//! before its label (`picture.rs`). As the page opens the rows come in from the left, one shortly after the other.

use blackbox_ui::Rect;

use super::dialog::wrap;
use super::layout::{self, MenuFrame};
use super::{Align, Parts, picture, shop, tabs};
use crate::ui::theme::custom::plate::RULE_WIDTH;
use crate::ui::theme::custom::shape::{Shape, clear, ease_out};
use crate::ui::theme::custom::text::{Label, size};
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{MenuEntry, MenuHint, MenuList, MenuValue};

/// A disabled row's alpha, and an idle row's.
pub(super) const DISABLED: f32 = 0.40;
const IDLE: f32 = 0.86;
/// The alpha of the slat under an idle settings row.
const SLAT: f32 = 0.50;
/// The description's text size: the size `wrap` measures at.
pub(super) const DESCRIPTION: f32 = 13.0;
/// The distance between two of its lines.
const LINE_PITCH: f32 = 17.0;
/// The scroll track: its gap from the rows and its width.
const TRACK_GAP: f32 = 9.0;
const TRACK_WIDTH: f32 = 3.0;
/// How long a row takes to come in and how far it travels, when the first one starts, and how long after it the last one
/// of any list does at most: a page stands within a quarter of a second, however many rows it has.
const ROW_SECS: f32 = 0.14;
const ROW_TRAVEL: f32 = 46.0;
const ROW_FROM: f32 = 0.04;
const ROW_SPREAD: f32 = 0.07;
/// The row that starts halfway through that time. The rows before it are further apart than the ones after.
const ROW_HALF: f32 = 4.0;
/// How far the selected label steps right of the others.
const STEP: f32 = 7.0;
/// The card about the selected setting: its gap from the rows, the least width it needs and the room inside it.
const CARD_GAP: f32 = 34.0;
const CARD_LEAST: f32 = 170.0;
const CARD_PAD: f32 = 14.0;

/// The colour key and alpha of a row's text: the accent's own text colour on the selected slab, else the primary colour,
/// dimmed when disabled. A disabled row stays dark on the slab: its lock tells it.
pub(super) fn row_colour(entry: &MenuEntry, selected: bool) -> (&'static str, f32) {
    match (entry.enabled, selected) {
        (_, true) => (keys::ON_ACCENT, 1.0),
        (true, false) => (keys::TEXT, IDLE),
        (false, false) => (keys::TEXT, DISABLED),
    }
}

/// When row `i` of a page starts to come in, seconds after the page opened.
pub(super) fn row_start(i: usize) -> f32 {
    ROW_FROM + ROW_SPREAD * i as f32 / (i as f32 + ROW_HALF)
}

/// The size of the count over a list that scrolls, and the gap it keeps from the last key of a row of tabs.
const COUNT_SIZE: f32 = 13.0;
const COUNT_GAP: f32 = 9.0;

/// How much higher the title stands over a list with the count between the two.
const TITLE_LIFT: f32 = 8.0;

/// The count of a list that scrolls: which entry is selected, and of how many.
pub(super) fn count_labels(at: usize, count: usize) -> [Label; 2] {
    let total = Label::numeric(format!(" / {count}"), COUNT_SIZE).colour(keys::TEXT_SECONDARY);
    [Label::numeric(at.to_string(), COUNT_SIZE).colour(keys::ACCENT), total]
}

/// Where the count of `count` entries ends: over the right end of the rows, or past the last key of the tabs when those
/// among `hints` reach that far.
pub(super) fn count_right(hints: &[MenuHint], count: usize, frame: &MenuFrame, wide: bool) -> f32 {
    let right = frame.row_right(wide);
    let Some(tabs) = tabs::row(hints, frame) else { return right };
    let width: f32 = count_labels(count, count).iter().map(|label| label.width(frame.sizing())).sum();
    right.max(tabs.keys[1].0.rect.max_x() + COUNT_GAP * frame.scale() + width)
}

impl Parts<'_, '_> {
    /// The list, with the selection slab at `plate_y` (where its glide has it), or no slab when the selected entry is
    /// out of view.
    pub(super) fn list(&mut self, list: &MenuList, plate_y: Option<f32>) {
        let frame = self.frame();
        let wide = list.has_values();
        let count = list.entries.len();
        let first = layout::first_shown(list.first, count);
        let shown = layout::shown(count - first);
        self.backdrop(list.style, frame.row_right(wide), wide);
        // The tabs and the count stand between the title's stroke and the rows.
        let title_y = match (tabs::shown(&list.hints), count > layout::MAX_ROWS) {
            (false, true) => frame.title_y() - frame.sizing().units(TITLE_LIFT),
            _ => tabs::title_y(&list.hints, &frame),
        };
        self.heading(&list.title, title_y);
        self.tabs(&list.hints);
        self.counter(list, wide);
        if wide || shop::sells(list) {
            self.slats(list, (first, shown), wide);
        }
        if let Some(row) = self.pace().left.and_then(|row| row.checked_sub(first)).filter(|row| *row < shown) {
            self.afterglow(frame.row_rect(frame.row_y(row), wide));
        }
        if let Some(y) = plate_y {
            self.selection(frame.row_rect(y, wide));
        }
        for (i, entry) in list.entries.iter().skip(first).take(shown).enumerate() {
            self.row(list, entry, (first + i, i), wide);
        }
        self.scroll_track((first, shown, count), wide);
        self.description(list, wide);
        self.footer(&list.hints);
    }

    /// The page's title, above the list.
    pub(super) fn title(&mut self, title: &str) {
        let y = self.frame().title_y();
        self.heading(title, y);
    }

    /// Which entry is selected and how many there are, over the right end of a list that scrolls.
    fn counter(&mut self, list: &MenuList, wide: bool) {
        let count = list.entries.len();
        if count <= layout::MAX_ROWS {
            return;
        }
        let frame = self.frame();
        // On the line of the tabs, on a page that has them.
        let y = match tabs::shown(&list.hints) {
            true => frame.tabs_y(),
            false => frame.list_top() - frame.sizing().units(11.0),
        };
        let right = count_right(&list.hints, count, &frame, wide);
        let [at, total] = count_labels(list.selected + 1, count);
        let width = total.width(frame.sizing());
        self.lettered(total, (right, y), Align::Right);
        self.lettered(at, (right - width, y), Align::Right);
    }

    /// How far row `i` of the shown ones has come in, 0 to 1.
    pub(super) fn arrived(&self, i: usize) -> f32 {
        ease_out(self.pace().open - row_start(i), ROW_SECS)
    }

    /// The dark slat under every row of settings or of parts, so a row reads across to its value or its mark.
    fn slats(&mut self, list: &MenuList, (first, shown): (usize, usize), wide: bool) {
        let frame = self.frame();
        let ink = self.colour(keys::INK, SLAT);
        let mut slats = Shape::new();
        for (i, entry) in list.entries.iter().skip(first).take(shown).enumerate() {
            if !entry.flags.highlightable {
                continue;
            }
            let rect = frame.row_rect(frame.row_y(i), wide);
            slats = slats.shaded(rect, [fade(ink, self.arrived(i)), fade(ink, 0.7 * self.arrived(i))]);
        }
        self.shape(slats);
    }

    /// One entry: row `index` of the list, drawn as the `i`th shown one.
    fn row(&mut self, list: &MenuList, entry: &MenuEntry, (index, i): (usize, usize), wide: bool) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let selected = index == list.selected;
        let y = frame.row_y(i);
        let come = self.arrived(i);
        let travel = -ROW_TRAVEL * s * (1.0 - come);
        if !entry.flags.highlightable {
            self.section(&entry.label, y, wide, come);
            return;
        }
        if let MenuValue::Song { source, .. } = &entry.value {
            self.song(&entry.label, source.as_deref(), selected, y, travel, come);
            return self.value(entry, selected, y, None, come);
        }
        let lit = self.on_slab(y);
        let (colour, alpha) = row_colour(entry, lit);
        let text = entry.label.to_uppercase();
        let label = match wide {
            true => Label::label(text, size::SETTING_ROW),
            false => Label::display(text, size::MENU_ROW),
        };
        let label = label.colour(colour).opacity(alpha * come);
        // An action has its text across the row and no value.
        if entry.flags.centered {
            let plate = frame.row_rect(y, wide);
            let label = label.fitted(plate.w - 2.0 * (frame.text_left() - plate.min_x()), sizing);
            self.text(label, (plate.x + travel, y), Align::Centre);
            return;
        }
        let step = match selected {
            true => STEP * s * ease_out(self.pace().moved, 0.12),
            false => 0.0,
        };
        // The room a picture takes before every label, when the list has pictures.
        let pictures = picture::shift(list, s);
        if pictures > 0.0 {
            self.picture(entry, lit, (frame.text_left() + travel + step, y), come);
        }
        let room = (frame.label_room(wide) - pictures - STEP * s - shop::mark_room(entry, sizing, s)).max(0.0);
        self.text(label.fitted(room, sizing), (frame.text_left() + pictures + travel + step, y), Align::Left);
        if let MenuValue::Part(part) = &entry.value {
            self.part_mark(entry, part, lit, y, come);
        }
        if !wide {
            return;
        }
        let nudge = list.nudge.filter(|nudge| nudge.row == index).map(|nudge| (nudge.forward, nudge.age));
        self.value(entry, selected, y, nudge, come);
    }

    /// A section's name in small accent capitals, with a hairline to the end of the row.
    pub(super) fn section(&mut self, name: &str, y: f32, wide: bool, come: f32) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let label = Label::heading(name.to_uppercase(), size::SECTION).colour(keys::ACCENT).opacity(come);
        let left = frame.text_left();
        let drop = 3.0 * s;
        let from = left + label.width(sizing) + 10.0 * s;
        self.text(label, (left, y + drop), Align::Left);
        let to = from + (frame.row_right(wide) - from) * come;
        let line = Rect::new((from + to) / 2.0, y + drop, (to - from).max(0.0), RULE_WIDTH * s);
        let accent = self.colour(keys::ACCENT, 0.5);
        self.shape(Shape::new().upright().across(line, accent, clear(accent)));
    }

    /// A line about the page beside the title's stroke (the playlist's order, a LAN page's status). Nothing for an empty
    /// line.
    pub(super) fn subtitle(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let frame = self.frame();
        let y = frame.list_top() - frame.sizing().units(8.0);
        let line = Label::label(text.to_owned(), DESCRIPTION).colour(keys::TEXT_SECONDARY);
        self.text(line, (frame.text_left(), y), Align::Left);
    }

    /// A slim track right of the rows with a thumb for the shown part, when the list is longer than a screenful.
    pub(super) fn scroll_track(&mut self, (first, shown, count): (usize, usize, usize), wide: bool) {
        if shown == 0 || count <= shown {
            return;
        }
        let frame = self.frame();
        let s = frame.scale() * frame.drawn();
        let x = frame.row_right(wide) + (TRACK_GAP + TRACK_WIDTH / 2.0) * s;
        let (top, height) = (frame.list_top(), frame.pitch() * layout::MAX_ROWS as f32);
        let thumb = height * shown as f32 / count as f32;
        let thumb_y = top + height * first as f32 / count as f32 + thumb / 2.0;
        let (track, grip) = (self.colour(keys::TEXT, 0.10), self.colour(keys::TEXT, 0.55));
        let shape = Shape::new()
            .upright()
            .slab(Rect::new(x, top + height / 2.0, TRACK_WIDTH * s, height), track)
            .slab(Rect::new(x, thumb_y, TRACK_WIDTH * s, thumb), grip);
        self.shape(shape);
    }

    /// What the page says about the selected entry: a card at the right of a settings page, or a line above the footer
    /// where there is no room for one.
    pub(super) fn description(&mut self, list: &MenuList, wide: bool) {
        if list.message.is_empty() {
            return;
        }
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let left = frame.row_right(wide) + CARD_GAP * s;
        let room = frame.safe().max_x() - left;
        let shown = ease_out(self.told("message", &list.message), 0.18);
        if !wide || room < CARD_LEAST * s {
            let text = wrap(&list.message, frame.safe().w * 0.6, sizing).into_iter().next().unwrap_or_default();
            let line = Label::label(text, DESCRIPTION).colour(keys::TEXT).opacity(0.85 * shown);
            self.text(line, (frame.text_left(), frame.footer_y()), Align::Left);
            return;
        }
        let pad = CARD_PAD * s;
        let lines = wrap(&list.message, room - 2.0 * pad, sizing);
        let pitch = sizing.units(LINE_PITCH);
        let name = list.entries.get(list.selected).map(|entry| entry.label.to_uppercase()).unwrap_or_default();
        let head = sizing.units(28.0);
        let height = head + lines.len() as f32 * pitch + 2.0 * pad;
        let top = frame.list_top();
        let card = Rect::new(left + room / 2.0, top + height / 2.0, room, height);
        let (ink, accent) = (self.colour(keys::INK, 0.78), self.colour(keys::ACCENT, 1.0));
        let rule = Rect::new(left + 17.0 * s, top, 34.0 * s, 2.5 * s);
        self.shape(Shape::new().upright().slab(card, ink).slab(rule, accent));
        let named = ease_out(self.told("name", &name), 0.18);
        let title = Label::display(name, 18.0).fitted(room - 2.0 * pad, sizing).opacity(named);
        self.text(title, (left + pad, top + pad + head * 0.4), Align::Left);
        for (i, line) in lines.into_iter().enumerate() {
            let y = top + pad + head + (i as f32 + 0.5) * pitch;
            let text = Label::label(line, DESCRIPTION).colour(keys::TEXT).opacity(0.82 * shown);
            self.text(text, (left + pad, y), Align::Left);
        }
    }
}

//! The results of a race or a pursuit (`RaceResults`, `MenuStyle::Report`): the title, the place or the time set large
//! with a few facts beside it, and under them the lines of the page. The player's own line stands on a tick of the
//! accent; a racer's gap to the player has a column of its own. When the page can be about another racer, the name is
//! at the right of the title between two arrows that take a click ([`row_at`]). A page that ends in a choice (the ticket
//! after a bust) has its answers side by side under the lines, the one in focus on the accent.

use blackbox_ui::Rect;
use glam::Vec2;

use super::layout::MenuFrame;
use super::list::row_colour;
use super::{Align, Parts};
use crate::ui::theme::custom::shape::{Shape, clear, ease_out};
use crate::ui::theme::custom::text::{Label, Sizing, size};
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{Headline, MenuEntry, MenuList, MenuValue, ResultLine, ResultMark};

/// The page's width, at scale 1.
const WIDTH: f32 = 468.0;
/// The figure's middle, the columns' names and the first line's top below the list's top, at text size 1.
const FIGURE_Y: f32 = 23.0;
const COLUMNS_Y: f32 = 63.0;
const LINES_Y: f32 = 72.0;
/// A line's pitch at text size 1, the gap between two of them, and the room kept above the footer.
const PITCH: f32 = 23.0;
const GAP: f32 = 2.0;
const FOOTER_GAP: f32 = 20.0;
/// The text sizes: the figure, what follows it, a fact, a line and its number.
const FIGURE: f32 = 70.0;
const OF: f32 = 30.0;
const FACT: f32 = 22.0;
const LINE: f32 = 15.5;
const LEAD: f32 = 17.0;
const NAME: f32 = 19.0;
/// The space after the figure and between two facts.
const FACT_GAP: f32 = 30.0;
/// The columns: the least room before a number, its right edge and the gap to the label, from the line's left, and the
/// value's right edge from its right, with a gap column after it and without. A long number moves its column right.
const LEAD_LEFT: f32 = 14.0;
const LEAD_RIGHT: f32 = 38.0;
const LEAD_GAP: f32 = 14.0;
const BARE_LEFT: f32 = 16.0;
const VALUE_RIGHT: f32 = 92.0;
const LAST_RIGHT: f32 = 16.0;
/// The tick before the player's line.
const TICK: f32 = 4.0;
/// An arrow beside the racer's name: its height, its stroke, its distance from the name and half the side a click has.
const ARROW: f32 = 9.0;
const ARROW_STROKE: f32 = 2.2;
const ARROW_GAP: f32 = 15.0;
const ARROW_REACH: f32 = 13.0;
/// The answers: their height, their distance from the lines and from each other, and the text's size and inset.
const ANSWER: f32 = 32.0;
const ANSWER_TOP: f32 = 12.0;
const ANSWER_GAP: f32 = 10.0;
const ANSWER_TEXT: f32 = 17.0;
const ANSWER_PAD: f32 = 16.0;

/// Where the parts of a results page are, in one menu frame.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Page {
    left: f32,
    right: f32,
    top: f32,
    pitch: f32,
    scale: f32,
}

impl Page {
    fn of(frame: &MenuFrame, lines: usize, answers: usize) -> Self {
        let (s, sizing) = (frame.scale(), frame.sizing());
        let left = frame.plate_left();
        let top = frame.list_top() + sizing.units(LINES_Y);
        let below = match answers {
            0 => 0.0,
            _ => sizing.units(ANSWER_TOP + ANSWER),
        };
        let room = (frame.footer_y() - FOOTER_GAP * s - below - top) / lines.max(1) as f32;
        let right = (left + WIDTH * s).min(frame.safe().max_x());
        Self { left, right, top, pitch: sizing.units(PITCH).min(room), scale: s }
    }

    fn line(&self, i: usize) -> Rect {
        let y = self.top + self.pitch * (i as f32 + 0.5);
        Rect::new((self.left + self.right) / 2.0, y, self.right - self.left, self.pitch - GAP * self.scale)
    }

    /// The `i`th of `count` answers under `lines` lines.
    fn answer(&self, lines: usize, (i, count): (usize, usize), sizing: Sizing) -> Rect {
        let gap = ANSWER_GAP * self.scale;
        let width = (self.right - self.left - gap * (count.max(1) - 1) as f32) / count.max(1) as f32;
        let y = self.top + self.pitch * lines as f32 + sizing.units(ANSWER_TOP + ANSWER / 2.0);
        let x = self.left + i as f32 * (width + gap) + width / 2.0;
        Rect::new(x, y, width, sizing.units(ANSWER))
    }
}

/// The racer's name as the page writes it.
fn name_label(name: &str) -> Label {
    Label::display(name.to_uppercase(), NAME)
}

/// The middles of the two arrows beside the racer's name, which ends at the right of the page.
fn arrows(name: &str, frame: &MenuFrame) -> [Vec2; 2] {
    let (s, y) = (frame.scale(), frame.title_y());
    let last = Page::of(frame, 1, 0).right - ARROW * s / 2.0;
    let first = last - 2.0 * ARROW_GAP * s - name_label(name).width(frame.sizing());
    [Vec2::new(first, y), Vec2::new(last, y)]
}

/// What takes a click on a results page: an answer, as its entry's index; or an arrow beside the racer's name, 0 to the
/// racer before and 1 to the one after.
pub fn row_at(point: Vec2, list: &MenuList, aspect: f32, text_size: f32) -> Option<usize> {
    let frame = MenuFrame::new(aspect, text_size);
    if list.message.is_empty() {
        let (lines, answers) = (lines(list).len(), answers(list));
        let page = Page::of(&frame, lines, answers.len());
        let on = |i: usize| page.answer(lines, (i, answers.len()), frame.sizing()).contains(point.x, point.y);
        return (0..answers.len()).find(|&i| on(i)).map(|i| answers[i].0);
    }
    let reach = ARROW_REACH * frame.scale();
    arrows(&list.message, &frame).iter().position(|at| (point - *at).abs().max_element() <= reach)
}

/// The lines of `list`, without the headline and the columns' names.
fn lines(list: &MenuList) -> Vec<(&MenuEntry, &ResultLine)> {
    let line = |entry| match_line(entry).map(|line| (entry, line));
    list.entries.iter().filter(|entry| entry.flags.highlightable).filter_map(line).collect()
}

/// The answers a page ends in, with their entries' indices.
fn answers(list: &MenuList) -> Vec<(usize, &MenuEntry)> {
    list.entries.iter().enumerate().filter(|(_, entry)| matches!(entry.value, MenuValue::Choice { .. })).collect()
}

fn match_line(entry: &MenuEntry) -> Option<&ResultLine> {
    match &entry.value {
        MenuValue::Result(line) => Some(line),
        _ => None,
    }
}

/// The left of the labels from the line's left: after the numbers, or at the line's start without them.
fn label_left(columns: Columns, scale: f32) -> f32 {
    columns.lead.map_or(BARE_LEFT * scale, |right| right + LEAD_GAP * scale)
}

/// Which columns the lines of a page use.
#[derive(Clone, Copy)]
struct Columns {
    /// The right edge of the numbers, from the line's left; `None` without numbers.
    lead: Option<f32>,
    gap: bool,
}

impl Parts<'_, '_> {
    /// The results page of `list`.
    pub(super) fn report(&mut self, list: &MenuList) {
        let frame = self.frame();
        let lines = lines(list);
        let answers = answers(list);
        let page = Page::of(&frame, lines.len(), answers.len());
        self.backdrop(list.style, page.right, true);
        self.title(&list.title);
        self.racer(&list.message);
        let headline = list.entries.iter().find_map(|entry| match &entry.value {
            MenuValue::Headline(headline) => Some(headline),
            _ => None,
        });
        if let Some(headline) = headline {
            self.headline(headline, &page);
        }
        let columns =
            Columns { lead: self.lead_right(&lines), gap: lines.iter().any(|(_, line)| !line.gap.is_empty()) };
        let names = list.entries.iter().find(|entry| !entry.flags.highlightable);
        if let Some((entry, names)) = names.and_then(|entry| match_line(entry).map(|line| (entry, line))) {
            self.column_names(&entry.label, names, columns, &page);
        }
        let count = lines.len();
        for (i, (entry, line)) in lines.into_iter().enumerate() {
            self.result(&entry.label, line, columns, (i, page.line(i)));
        }
        for (i, (index, entry)) in answers.iter().enumerate() {
            let rect = page.answer(count, (i, answers.len()), frame.sizing());
            self.payment(entry, *index == list.selected, rect, count + 4);
        }
        self.footer(&list.hints);
    }

    /// One answer over `rect`: what it does at its left, what it takes at its right. It comes in as the `place`th line.
    fn payment(&mut self, entry: &MenuEntry, selected: bool, rect: Rect, place: usize) {
        let (s, sizing) = (self.frame().scale(), self.frame().sizing());
        let come = self.arrived(place);
        let (colour, alpha) = row_colour(entry, selected);
        match selected {
            true => self.selection(rect),
            false => {
                let ink = self.colour(keys::INK, 0.62 * come);
                self.shape(Shape::new().shaded(rect, [ink, fade(ink, 0.8)]));
            }
        }
        let pad = ANSWER_PAD * s;
        let value = match &entry.value {
            MenuValue::Choice { text, .. } => text.clone(),
            _ => String::new(),
        };
        let value = Label::numeric(value, LINE).colour(colour).opacity(alpha * come);
        let room = (rect.w - 2.5 * pad - value.width(sizing)).max(0.0);
        let label = Label::display(entry.label.to_uppercase(), ANSWER_TEXT).fitted(room, sizing);
        self.text(label.colour(colour).opacity(alpha * come), (rect.min_x() + pad, rect.y), Align::Left);
        self.text(value, (rect.max_x() - pad, rect.y), Align::Right);
    }

    /// The right edge of the column of numbers that fits those of `lines`, from the line's left.
    fn lead_right(&self, lines: &[(&MenuEntry, &ResultLine)]) -> Option<f32> {
        if lines.iter().all(|(_, line)| line.lead.is_empty() && line.mark == ResultMark::None) {
            return None;
        }
        let frame = self.frame();
        let widths = lines.iter().map(|(_, line)| Label::stencil(line.lead.clone(), LEAD).width(frame.sizing()));
        Some(widths.fold(LEAD_RIGHT * frame.scale(), |right, width| right.max(LEAD_LEFT * frame.scale() + width)))
    }

    /// The racer the page is about, between the arrows to the others.
    fn racer(&mut self, name: &str) {
        if name.is_empty() {
            return;
        }
        let frame = self.frame();
        let s = frame.scale();
        let [first, last] = arrows(name, &frame);
        let white = self.colour(keys::TEXT, 0.72);
        let arrows = Shape::new().chevron((first.x, first.y), ARROW * s, ARROW_STROKE * s, -1.0, white).chevron(
            (last.x, last.y),
            ARROW * s,
            ARROW_STROKE * s,
            1.0,
            white,
        );
        self.shape(arrows);
        self.text(name_label(name), ((first.x + last.x) / 2.0, first.y), Align::Centre);
    }

    /// The figure, large, and the facts beside it one after the other.
    fn headline(&mut self, headline: &Headline, page: &Page) {
        let frame = self.frame();
        let (s, sizing) = (page.scale, frame.sizing());
        let open = self.pace().open;
        let y = frame.list_top() + sizing.units(FIGURE_Y);
        let come = ease_out(open - 0.05, 0.26);
        let colour = match headline.won {
            true => keys::ACCENT,
            false => keys::TEXT,
        };
        let figure = Label::stencil(headline.figure.clone(), FIGURE).colour(colour).opacity(come);
        // A short figure is as tall as the space allows; a time is wider, and set smaller to leave room for the facts.
        let figure = figure.fitted((page.right - page.left) * 0.48, sizing);
        let left = frame.text_left() - 34.0 * s * (1.0 - come);
        let mut x = left + figure.width(sizing);
        self.text(figure, (left, y), Align::Left);
        if !headline.of.is_empty() {
            let of = Label::stencil(headline.of.clone(), OF).colour(keys::TEXT_SECONDARY).opacity(come);
            let width = of.width(sizing);
            self.text(of, (x + 6.0 * s, y + sizing.units((FIGURE - OF) * 0.30)), Align::Left);
            x += 6.0 * s + width;
        }
        for (i, (name, value)) in headline.facts.iter().enumerate() {
            x += FACT_GAP * s;
            let shown = ease_out(open - 0.14 - 0.06 * i as f32, 0.22);
            let slide = -14.0 * s * (1.0 - shown);
            let name = Label::heading(name.to_uppercase(), size::HEADING + 1.0).colour(keys::TEXT_SECONDARY);
            let value = Label::numeric(value.clone(), FACT).colour(keys::TEXT);
            let width = name.width(sizing).max(value.width(sizing));
            self.text(name.opacity(shown), (x + slide, y - sizing.units(9.0)), Align::Left);
            self.text(value.opacity(shown), (x + slide, y + sizing.units(9.0)), Align::Left);
            x += width;
        }
    }

    /// The names of the columns over the lines.
    fn column_names(&mut self, about: &str, names: &ResultLine, columns: Columns, page: &Page) {
        let frame = self.frame();
        let s = page.scale;
        let y = frame.list_top() + frame.sizing().units(COLUMNS_Y);
        let name = |text: &str| Label::heading(text.to_uppercase(), size::HEADING).colour(keys::TEXT_SECONDARY);
        // The number's own name is wider than its column, so it has the place of the label when that has no name.
        let (left, text) = match about.is_empty() {
            true => (page.left + BARE_LEFT * s, &names.lead[..]),
            false => (page.left + label_left(columns, s), about),
        };
        self.text(name(text), (left, y), Align::Left);
        self.text(name(&names.value), (value_right(page.right, columns, s), y), Align::Right);
    }

    /// The `i`th line, over `row`.
    fn result(&mut self, about: &str, line: &ResultLine, columns: Columns, (i, row): (usize, Rect)) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let come = self.arrived(i + 3);
        let travel = -30.0 * s * (1.0 - come);
        let alpha = come
            * match line.mark {
                ResultMark::Banked => 0.5,
                _ => 1.0,
            };
        let (ink, accent) = (self.colour(keys::INK, 0.5 * come), self.colour(keys::ACCENT, come));
        let ground = Shape::new().shaded(row, [ink, fade(ink, 0.7)]);
        let ground = match line.mine {
            true => ground
                .shaded(row, [fade(accent, 0.30), clear(accent)])
                .slab(Rect::new(row.min_x() + TICK * s / 2.0, row.y, TICK * s, row.h), accent),
            false => ground,
        };
        self.shape(ground);
        self.mark(line.mark, (row.min_x() + 28.0 * s + travel, row.y), alpha);
        let (own, quiet) = match line.mine {
            true => (keys::ACCENT, keys::TEXT),
            false => (keys::TEXT, keys::TEXT_SECONDARY),
        };
        if let Some(edge) = columns.lead {
            let lead = Label::stencil(line.lead.clone(), LEAD).colour(own).opacity(alpha);
            self.text(lead, (row.min_x() + edge + travel, row.y), Align::Right);
        }
        let right = value_right(row.max_x(), columns, s);
        let value = Label::numeric(line.value.clone(), LINE).colour(keys::TEXT).opacity(alpha);
        let from = row.min_x() + label_left(columns, s);
        let room = (right - value.width(sizing) - 10.0 * s - from).max(0.0);
        let about = Label::label(about.to_owned(), LINE).fitted(room, sizing).colour(keys::TEXT).opacity(alpha);
        self.text(about, (from + travel, row.y), Align::Left);
        self.text(value, (right, row.y), Align::Right);
        let gap = Label::numeric(line.gap.clone(), LINE - 1.5).colour(quiet).opacity(alpha);
        self.text(gap, (row.max_x() - LAST_RIGHT * s, row.y), Align::Right);
    }

    /// The box of a checklist's line, ticked or not, at `at`.
    fn mark(&mut self, mark: ResultMark, (x, y): (f32, f32), alpha: f32) {
        if mark == ResultMark::None {
            return;
        }
        let s = self.frame().scale();
        let at = |dx: f32, dy: f32| Vec2::new(x + dx * s, y + dy * s);
        if mark == ResultMark::Empty {
            let faint = self.colour(keys::TEXT, 0.30 * alpha);
            self.shape(Shape::new().tile(at(0.0, 0.0), Vec2::new(8.0 * s, 0.0), 1.8 * s, faint));
            return;
        }
        let accent = self.colour(keys::ACCENT, alpha);
        let tick = Shape::new().tile(at(-3.2, 1.4), Vec2::new(4.2 * s, 4.2 * s), 2.2 * s, accent).tile(
            at(1.8, -0.6),
            Vec2::new(-6.6 * s, 8.2 * s),
            2.2 * s,
            accent,
        );
        self.shape(tick);
    }
}

/// Where the values end on a page that ends at `right`: before the gaps when it has them.
fn value_right(right: f32, columns: Columns, s: f32) -> f32 {
    let inset = match columns.gap {
        true => VALUE_RIGHT,
        false => LAST_RIGHT,
    };
    right - inset * s
}

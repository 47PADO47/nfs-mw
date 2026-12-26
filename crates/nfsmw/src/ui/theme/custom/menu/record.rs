//! The rap sheet (`MenuStyle::RapSheet`): its pages as rows at the left, and what the selected one says on a tall sheet at
//! the right, so the pages are read by moving over them. The sheet has the page's name, a line or two, a row of facts and
//! a table whose rows close up until they fit.

use blackbox_ui::Rect;

use super::dialog::wrap;
use super::{Align, Parts, shop, tracks};
use crate::ui::theme::custom::shape::{Shape, clear, ease_out};
use crate::ui::theme::custom::text::{Label, size};
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{MenuList, PartCard, Table, TableRow};

/// The room inside the sheet, its name and the lines under it.
const PAD: f32 = 16.0;
const NAME: f32 = 22.0;
const NAME_ROOM: f32 = 28.0;
const LINE: f32 = 13.0;
const LINE_PITCH: f32 = 17.0;
/// The facts: their room, their value's drop and size, and the least gap between two.
const FACTS: f32 = 42.0;
const FACT_DROP: f32 = 16.0;
const FACT_SIZE: f32 = 18.0;
const FACT_GAP: f32 = 22.0;
/// The table: its largest pitch, its text at that pitch, the room of the columns' names, and where the middle column ends
/// as a share of the row.
const PITCH: f32 = 23.0;
const CELL: f32 = 14.0;
const LEAST_CELL: f32 = 9.0;
const COLUMNS: f32 = 18.0;
const MIDDLE: f32 = 0.72;
const INSET: f32 = 8.0;
const TICK: f32 = 3.0;

impl Parts<'_, '_> {
    /// What stands beside the rows of the rap sheet.
    pub(super) fn record(&mut self, list: &MenuList) {
        let Some(card) = shop::card(list) else { return };
        self.filters(card);
        let frame = self.frame();
        let Some(sheet) = tracks::sheet(&frame) else { return };
        let (s, sizing) = (frame.scale(), frame.sizing());
        let come = ease_out(self.pace().open - 0.05, 0.28);
        let sheet = Rect { x: sheet.x + 26.0 * s * (1.0 - come), ..sheet };
        let (ink, accent) = (self.colour(keys::INK, 0.86 * come), self.colour(keys::ACCENT, come));
        let rule = Rect::new(sheet.min_x() + 26.0 * s, sheet.min_y(), 52.0 * s, 2.5 * s);
        self.shape(Shape::new().upright().slab(sheet, ink).slab(rule, accent));

        let shown = come.min(ease_out(self.told("name", &card.name), 0.18));
        let (left, right) = (sheet.min_x() + PAD * s, sheet.max_x() - PAD * s);
        let mut y = sheet.min_y() + PAD * s;
        let name = Label::display(card.name.to_uppercase(), NAME).fitted(right - left, sizing).opacity(shown);
        self.text(name, (left, y + sizing.units(NAME_ROOM) * 0.4), Align::Left);
        y += sizing.units(NAME_ROOM);
        let shown = come.min(ease_out(self.told("lines", &card.lines), 0.18));
        let pitch = sizing.units(LINE_PITCH);
        for line in card.lines.iter().flat_map(|line| wrap(line, right - left, sizing)) {
            let label = Label::label(line, LINE).colour(keys::TEXT).opacity(0.8 * shown);
            self.text(label, (left, y + pitch / 2.0), Align::Left);
            y += pitch;
        }
        let shown = come.min(ease_out(self.told("facts", &card.price), 0.18));
        y = self.record_facts(card, (left, right, y), shown);
        let shown = come.min(ease_out(self.told("table", &card.table), 0.18));
        self.table(&card.table, Rect::new(sheet.x, (y + sheet.max_y()) / 2.0, sheet.w, sheet.max_y() - y), shown);
    }

    /// The facts of the page, spread over its width. Returns where what is under them starts.
    fn record_facts(&mut self, card: &PartCard, (left, right, y): (f32, f32, f32), shown: f32) -> f32 {
        if card.price.is_empty() {
            return y;
        }
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let mut x = left;
        for fact in &card.price {
            let name = Label::heading(fact.name.to_uppercase(), size::HEADING).colour(keys::TEXT_SECONDARY);
            let value = Label::numeric(fact.value.clone(), FACT_SIZE).colour(keys::TEXT);
            let width = name.width(sizing).max(value.width(sizing));
            // A fact with no room left is left out: the page's table says the rest.
            if x + width > right + s {
                break;
            }
            self.text(name.opacity(shown), (x, y + sizing.units(8.0)), Align::Left);
            self.text(value.opacity(shown), (x, y + sizing.units(8.0 + FACT_DROP)), Align::Left);
            x += width + FACT_GAP * s;
        }
        y + sizing.units(FACTS)
    }

    /// `table` in `room`, whose lower end is the sheet's.
    fn table(&mut self, table: &Table, room: Rect, shown: f32) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let mut top = room.min_y();
        let named = table.columns.iter().any(|name| !name.is_empty());
        let (left, right) = (room.min_x() + PAD * s, room.max_x() - PAD * s);
        let ends = [left + INSET * s, left + MIDDLE * (right - left), right - INSET * s];
        if named {
            let y = top + sizing.units(COLUMNS) * 0.5;
            for (i, name) in table.columns.iter().enumerate().filter(|(_, name)| !name.is_empty()) {
                let label = Label::heading(name.to_uppercase(), size::HEADING).colour(keys::TEXT_SECONDARY);
                self.text(label.opacity(shown), (ends[i], y), side(i));
            }
            top += sizing.units(COLUMNS);
        }
        let space = (room.max_y() - PAD * s * 0.7 - top) / table.rows.len().max(1) as f32;
        let pitch = sizing.units(PITCH).min(space);
        let text = (CELL * pitch / sizing.units(PITCH)).max(LEAST_CELL);
        for (i, row) in table.rows.iter().enumerate() {
            let y = top + (i as f32 + 0.5) * pitch;
            let come = shown * ease_out(self.pace().open - 0.10 - i as f32 * 0.016, 0.2);
            let bar = Rect::new((left + right) / 2.0, y, right - left, pitch - 1.5 * s);
            self.table_row(row, bar, ends, (text, come), i % 2 == 0);
        }
    }

    fn table_row(&mut self, row: &TableRow, bar: Rect, ends: [f32; 3], (text, come): (f32, f32), even: bool) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let accent = self.colour(keys::ACCENT, come);
        let ground = match (row.mine, even) {
            (true, _) => Shape::new()
                .upright()
                .across(bar, fade(accent, 0.34), clear(accent))
                .slab(Rect::new(bar.min_x() + TICK * s / 2.0, bar.y, TICK * s, bar.h), accent),
            (false, true) => Shape::new().upright().slab(bar, self.colour(keys::TEXT, 0.05 * come)),
            (false, false) => Shape::new(),
        };
        self.shape(ground);
        let [about, middle, last] = &row.cells;
        let last = Label::numeric(last.clone(), text).colour(keys::TEXT).opacity(come);
        let middle = Label::label(middle.clone(), text).colour(keys::TEXT_SECONDARY).opacity(come);
        // Each cell stops before the one that is written from the other side.
        let middle_end = ends[1].min(ends[2] - last.width(sizing) - 10.0 * s);
        let middle = middle.fitted((middle_end - ends[0]) * 0.55, sizing);
        let about_end = middle_end - middle.width(sizing) - 8.0 * s;
        let key = match row.mine {
            true => keys::ACCENT,
            false => keys::TEXT,
        };
        let about = Label::label(about.clone(), text).colour(key).fitted((about_end - ends[0]).max(0.0), sizing);
        self.text(about.opacity(0.94 * come), (ends[0], bar.y), Align::Left);
        self.text(middle, (middle_end, bar.y), Align::Right);
        self.text(last, (ends[2], bar.y), Align::Right);
    }
}

/// Which side the `i`th column is written from.
fn side(i: usize) -> Align {
    match i {
        0 => Align::Left,
        _ => Align::Right,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{ASPECT, built, list, text_at, texts};
    use super::*;
    use crate::ui::theme::{CarFact, ElementId, MenuEntry, MenuStyle, MenuValue, PartRow};

    fn page(rows: usize) -> MenuList {
        let row = |i: usize| TableRow { cells: [format!("Rival {i}"), "Coupe".into(), i.to_string()], mine: i == 1 };
        let card = PartCard {
            name: "Rankings".into(),
            lines: vec!["Known to the police.".into()],
            price: vec![CarFact { name: "Bounty".into(), value: "12,000".into(), short: false }],
            table: Table { columns: ["Name".into(), String::new(), "Best".into()], rows: (0..rows).map(row).collect() },
            ..PartCard::default()
        };
        let value = MenuValue::Part(PartRow { card: Some(Box::new(card)), ..PartRow::default() });
        let entry = MenuEntry { value, ..MenuEntry::plain("Rankings", true) };
        MenuList { title: "Rap sheet".into(), entries: vec![entry], ..list(MenuStyle::RapSheet, 0) }
    }

    #[test]
    fn a_page_is_read_beside_its_row() {
        let nodes = built(ElementId::RapSheet, page(3));
        let drawn = texts(&nodes);
        for text in ["RAP SHEET", "Known to the police.", "BOUNTY", "12,000", "NAME", "BEST", "Rival 2", "Coupe"] {
            assert!(drawn.contains(&text), "{text:?} in {drawn:?}");
        }
        assert!(text_at(&nodes, "BOUNTY").world.w_axis.y < text_at(&nodes, "Rival 0").world.w_axis.y);
    }

    #[test]
    fn a_long_table_closes_up_to_stay_on_the_sheet() {
        let nodes = built(ElementId::RapSheet, page(16));
        let sheet = tracks::sheet(&super::super::layout::MenuFrame::new(ASPECT, 1.0)).unwrap();
        assert!(text_at(&nodes, "Rival 15").world.w_axis.y < sheet.max_y());
    }
}

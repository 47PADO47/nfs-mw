//! The lists of races (`MenuStyle::Tracks`: the track select and the challenge series): the races as rows at the left,
//! and at the right the map of the selected one, tall, on a dark sheet. What is known of the race stands over the foot of
//! its map, where the picture runs out into the sheet. The view of the map moves from race to race by itself (the
//! screen's own zoom), so the sheet stays where it is.

use blackbox_ui::{Component, Image, Rect};

use super::dialog::wrap;
use super::layout::MenuFrame;
use super::{Align, Parts, shop};
use crate::ui::theme::custom::notify::icon::icon;
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Shape, clear, ease_out};
use crate::ui::theme::custom::text::Label;
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{MenuList, MenuValue, PartCard, PartMark};

/// The sheet: its gap from the rows, its largest width, its top above the first row (under the title,
/// which may be long), and the room kept over the hints.
const GAP: f32 = 34.0;
const WIDTH: f32 = 372.0;
const UP: f32 = 1.0;
const FOOT: f32 = 26.0;
const PAD: f32 = 16.0;
/// How much of the map's height runs out into the sheet at its foot.
const FADE: f32 = 0.42;
/// The race's name, the pitch and size of the lines under it, and the row of facts at the foot.
const NAME_SIZE: f32 = 24.0;
const NAME_ROOM: f32 = 30.0;
const LINE_PITCH: f32 = 17.0;
const LINE_SIZE: f32 = 13.0;
const FACTS: f32 = 38.0;
const FACT_DROP: f32 = 16.0;
const FACT_SIZE: f32 = 19.0;
const FACT_GAP: f32 = 26.0;
/// The padlock over the map of a race that is locked, and how much of the map stays.
const LOCK: f32 = 46.0;
const LOCKED: f32 = 0.34;

/// The sheet at the right of the rows, `None` in a window with no room for one.
pub(super) fn sheet(frame: &MenuFrame) -> Option<Rect> {
    let s = frame.scale();
    let right = frame.safe().max_x();
    let left = (right - WIDTH * s).max(frame.row_right(false) + GAP * s);
    let (top, bottom) = (frame.list_top() - UP * s, frame.footer_y() - FOOT * s);
    (right - left > 160.0 * s).then(|| edges(left, top, right, bottom))
}

impl Parts<'_, '_> {
    /// What stands beside the rows of a list of races.
    pub(super) fn track(&mut self, list: &MenuList) {
        let Some(card) = shop::card(list) else { return };
        self.filters(card);
        if card.name.is_empty() {
            return;
        }
        let Some(sheet) = sheet(&self.frame()) else { return };
        let mark = match &list.entries[list.selected].value {
            MenuValue::Part(row) => row.mark,
            _ => PartMark::None,
        };
        let come = ease_out(self.pace().open - 0.05, 0.28);
        let sheet = Rect { x: sheet.x + 26.0 * self.frame().scale() * (1.0 - come), ..sheet };
        self.track_map(card, mark, sheet, come);
        self.track_facts(card, mark, sheet, come);
    }

    /// The sheet and the map on it.
    fn track_map(&mut self, card: &PartCard, mark: PartMark, sheet: Rect, come: f32) {
        let s = self.frame().scale();
        let ink = self.colour(keys::INK, 1.0);
        self.shape(Shape::new().upright().slab(sheet, fade(ink, 0.84 * come)));
        let map = Rect::new(sheet.x, sheet.min_y() + sheet.w.min(sheet.h) / 2.0, sheet.w, sheet.w.min(sheet.h));
        let locked = mark == PartMark::Locked;
        if let Some(picture) = card.map {
            let shown = match locked {
                true => LOCKED,
                false => 1.0,
            };
            // The picture is square: a sheet that is wider than tall shows a strip of it.
            let [u0, v0, u1, v1] = picture.uv;
            let trim = (1.0 - map.h / map.w) / 2.0 * (v1 - v0);
            let uv = [u0, v0 + trim, u1, v1 - trim];
            let tint = fade([255; 4], shown * come);
            let mut image = Image::raw(picture.texture).with_uv(uv).with_tint(tint);
            image.layout(self.cx(), map);
            self.add(image);
        }
        let foot = edges(map.min_x(), map.max_y() - map.h * FADE, map.max_x(), map.max_y());
        let accent = self.colour(keys::ACCENT, come);
        let rule = Rect::new(sheet.min_x() + 26.0 * s, sheet.min_y(), 52.0 * s, 2.5 * s);
        self.shape(Shape::new().upright().down(foot, clear(ink), fade(ink, 0.96 * come)).slab(rule, accent));
        if locked {
            let side = LOCK * s;
            let colour = self.colour(keys::TEXT, 0.9 * come);
            let at = Rect::new(map.x, map.y - map.h * 0.12, side, side);
            self.add(icon("locked", at, colour, blackbox_ui::DEFAULT_Z));
        }
    }

    /// The race's name and what is known of it, from the sheet's foot upwards.
    fn track_facts(&mut self, card: &PartCard, mark: PartMark, sheet: Rect, come: f32) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let come = come.min(ease_out(self.pace().moved, 0.18));
        let pad = PAD * s;
        let (left, right) = (sheet.min_x() + pad, sheet.max_x() - pad);
        let room = right - left;
        let mut y = sheet.max_y() - pad;
        if !card.price.is_empty() {
            y -= sizing.units(FACTS);
            let mut edge = right;
            for fact in card.price.iter().rev() {
                let at = (edge, y + sizing.units(9.0));
                edge -= self.fact_column(fact, at, (FACT_DROP, FACT_SIZE), come) + FACT_GAP * s;
            }
            y -= 6.0 * s;
        }
        let pitch = sizing.units(LINE_PITCH);
        let refusal = card.refusal.as_deref().map(|why| wrap(why, room, sizing)).unwrap_or_default();
        let lines: Vec<String> = card.lines.iter().flat_map(|line| wrap(line, room, sizing)).collect();
        for (text, key) in [(refusal, keys::DANGER), (lines, keys::TEXT)] {
            for line in text.into_iter().rev() {
                y -= pitch;
                let label = Label::label(line, LINE_SIZE).colour(key).opacity(0.88 * come);
                self.text(label, (left, y + pitch / 2.0), Align::Left);
            }
        }
        y -= sizing.units(NAME_ROOM) / 2.0;
        // The padlock over the map says it already.
        let word = match mark {
            PartMark::Locked => 0.0,
            mark => self.mark_word(mark, (right, y), come),
        };
        let name = Label::display(card.name.to_uppercase(), NAME_SIZE).fitted(room - word, sizing).opacity(come);
        self.text(name, (left, y), Align::Left);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{ASPECT, built, list, text_at, texts};
    use super::*;
    use crate::ui::theme::{CarFact, ElementId, MenuEntry, MenuIcon, MenuStyle, PartRow};

    fn page(mark: PartMark, refusal: Option<&str>) -> MenuList {
        let card = PartCard {
            name: "Ironwood estates".into(),
            refusal: refusal.map(str::to_owned),
            price: vec![CarFact { name: "Length".into(), value: "4.2 km".into(), short: false }],
            filters: vec!["College".into(), "All regions".into()],
            filter: 1,
            map: Some(MenuIcon { texture: 0x1234, uv: [0.2, 0.2, 0.6, 0.6] }),
            ..PartCard::default()
        };
        let row = PartRow { part: true, mark, card: Some(Box::new(card)), ..PartRow::default() };
        let entry = MenuEntry { value: MenuValue::Part(row), ..MenuEntry::plain("Ironwood estates", true) };
        MenuList { title: "Circuit".into(), entries: vec![entry], ..list(MenuStyle::Tracks, 0) }
    }

    #[test]
    fn a_race_stands_beside_the_rows_with_its_map_and_facts() {
        let nodes = built(ElementId::TrackSelect, page(PartMark::None, None));
        let drawn = texts(&nodes);
        for text in ["CIRCUIT", "IRONWOOD ESTATES", "LENGTH", "4.2 km", "ALL REGIONS"] {
            assert!(drawn.contains(&text), "{text:?} in {drawn:?}");
        }
        let maps = nodes.iter().filter(|n| matches!(n.kind, blackbox_feng::NodeKind::Image { texture: 0x1234, .. }));
        assert_eq!(maps.count(), 1);
        let sheet = sheet(&MenuFrame::new(ASPECT, 1.0)).unwrap();
        assert!(sheet.min_x() > MenuFrame::new(ASPECT, 1.0).row_right(false));
        assert!(text_at(&nodes, "LENGTH").world.w_axis.y > sheet.y, "the facts stand on the foot");
    }

    #[test]
    fn a_locked_race_says_what_opens_it() {
        let nodes = built(ElementId::TrackSelect, page(PartMark::Locked, Some("Beat Baron.")));
        assert!(texts(&nodes).contains(&"Beat Baron."));
    }

    #[test]
    fn a_narrow_window_keeps_the_sheet_off_the_rows() {
        for aspect in [4.0 / 3.0, ASPECT, 32.0 / 9.0] {
            let frame = MenuFrame::new(aspect, 1.0);
            if let Some(sheet) = sheet(&frame) {
                assert!(sheet.min_x() > frame.row_right(false) && sheet.max_x() <= frame.safe().max_x() + 1e-3);
            }
        }
    }
}

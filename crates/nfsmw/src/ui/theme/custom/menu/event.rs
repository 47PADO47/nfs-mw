//! The race a marker on the road offers (`MenuStyle::Event`): a narrow sheet at the right of the window, so the car and the
//! road stay in view beside it. From the top: the kind of race and what a win pays, the race's name, its route, what is
//! known of it, and the two answers side by side. The same geometry serves the drawing and the frontend's hit test
//! ([`row_at`]).

use blackbox_ui::{Component, Image, Rect};
use glam::Vec2;

use super::dialog::tape;
use super::layout::MenuFrame;
use super::list::row_colour;
use super::shade::Kind;
use super::tracks::{COLUMNS, FACTS};
use super::{Align, Parts, picture, shop};
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Shape, clear, ease_out};
use crate::ui::theme::custom::text::Label;
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{MenuEntry, MenuIcon, MenuList, PartCard};

/// The sheet at scale 1: its width, the room inside its edges, how far its foot is over the hints, and the tape along its top.
const WIDTH: f32 = 306.0;
const PAD: f32 = 14.0;
const FOOT: f32 = 24.0;
const TAPE: f32 = 5.0;
/// The rows of the sheet from the top down: the kind and the cash, the name, the map, a row of facts, and the answers.
const KIND: f32 = 36.0;
const NAME: f32 = 32.0;
const MAP: f32 = 146.0;
const ANSWERS: f32 = 30.0;
/// The room between them, and between the answers.
const GAP: f32 = 9.0;
const BETWEEN: f32 = 10.0;
/// The sizes of the text.
const KIND_SIZE: f32 = 14.0;
const NAME_SIZE: f32 = 27.0;
const FACT_DROP: f32 = 15.0;
const CASH_SIZE: f32 = 19.0;
const ANSWER_SIZE: f32 = 18.0;
/// How dark the frozen game is behind the sheet, and under the hints.
const SCENE: f32 = 0.22;
const HINTS: f32 = 0.86;
/// How far the sheet comes from, and how long it takes, in seconds.
const TRAVEL: f32 = 26.0;
const COME: (f32, f32) = (0.02, 0.18);

/// Where the parts of the sheet are.
#[derive(Clone, Copy, Debug, PartialEq)]
struct EventFrame {
    sheet: Rect,
    kind_y: f32,
    name_y: f32,
    map: Rect,
    facts_top: f32,
    answers: [Rect; 2],
}

impl EventFrame {
    /// The sheet of a race with `facts` facts.
    fn of(frame: &MenuFrame, facts: usize) -> Self {
        let (s, sizing) = (frame.scale(), frame.sizing());
        let (pad, gap) = (PAD * s, GAP * s);
        let right = frame.safe().max_x();
        let width = (WIDTH * s).min(frame.safe().w);
        let bottom = frame.footer_y() - FOOT * s;
        let rows = facts.div_ceil(COLUMNS) as f32 * sizing.units(FACTS);
        let (kind, name, answer) = (sizing.units(KIND), sizing.units(NAME), sizing.units(ANSWERS));
        let fixed = 2.0 * pad + kind + name + rows + answer + 3.0 * gap;
        // A large text size takes its room from the map.
        let map = (MAP * s).min(bottom - frame.safe().min_y() - fixed).max(0.0);
        let sheet = edges(right - width, bottom - fixed - map, right, bottom);
        let (left, inner) = (sheet.min_x() + pad, width - 2.0 * pad);
        let map_top = sheet.min_y() + pad + kind + name;
        let half = (inner - BETWEEN * s) / 2.0;
        let answers_y = sheet.max_y() - pad - answer / 2.0;
        let at = |i: f32| Rect::new(left + half / 2.0 + i * (half + BETWEEN * s), answers_y, half, answer);
        Self {
            sheet,
            kind_y: sheet.min_y() + pad + kind / 2.0,
            name_y: sheet.min_y() + pad + kind + name / 2.0,
            map: edges(sheet.min_x(), map_top + gap, sheet.max_x(), map_top + gap + map),
            facts_top: map_top + 2.0 * gap + map,
            answers: [at(0.0), at(1.0)],
        }
    }
}

/// The answer under a point.
pub fn row_at(point: Vec2, list: &MenuList, aspect: f32, text_size: f32) -> Option<usize> {
    let facts = shop::card(list).map_or(0, |card| card.price.len());
    let event = EventFrame::of(&MenuFrame::new(aspect, text_size), facts);
    event.answers.iter().position(|answer| answer.contains(point.x, point.y))
}

/// The part of the whole picture that fills a place `wide` times as wide as it is high, with everything `uv` shows in it:
/// the route keeps its shape and the city goes on at its sides. The second number is how much of the place it fills.
fn across([u0, v0, u1, v1]: [f32; 4], wide: f32) -> ([f32; 4], f32) {
    let wanted = (v1 - v0) * wide;
    let span = wanted.min(1.0).max(u1 - u0);
    let left = ((u0 + u1 - span) / 2.0).clamp(0.0, (1.0 - span).max(0.0));
    ([left, v0, left + span, v1], (span / wanted).min(1.0))
}

impl Parts<'_, '_> {
    /// The sheet of the race in `list`, with its answers and the hints.
    pub(super) fn event(&mut self, list: &MenuList) {
        let Some(card) = shop::card(list) else { return };
        let frame = self.frame();
        let (s, open) = (frame.scale(), self.pace().open);
        let come = ease_out(open - COME.0, COME.1);
        let rest = EventFrame::of(&frame, card.price.len());
        let shift = TRAVEL * s * (1.0 - come);
        let moved = |rect: Rect| Rect { x: rect.x + shift, ..rect };
        let event = EventFrame { sheet: moved(rest.sheet), map: moved(rest.map), ..rest };
        self.event_ground(&event, come);
        let icon = list.entries.iter().find_map(|entry| entry.icon);
        self.event_head(card, icon, &event, come);
        if let Some(map) = card.map {
            self.event_map(map, event.map, come);
        }
        let left = event.sheet.min_x() + PAD * s;
        let room = event.sheet.w - 2.0 * PAD * s;
        self.facts_grid(&card.price, (left, room, event.facts_top), come);
        for (i, (entry, rect)) in list.entries.iter().zip(rest.answers).enumerate() {
            self.event_answer(entry, i == list.selected, moved(rect), come);
        }
        self.footer(&list.hints);
    }

    /// The dark over the game and the sheet itself.
    fn event_ground(&mut self, event: &EventFrame, come: f32) {
        let frame = self.frame();
        let (s, window) = (frame.scale(), frame.window());
        let (ink, accent) = (self.colour(keys::INK, 1.0), self.colour(keys::ACCENT, come));
        let foot = edges(window.min_x(), event.sheet.max_y() - 20.0 * s, window.max_x(), window.max_y());
        let dim = Shape::new().upright().slab(window, fade(ink, SCENE)).down(foot, clear(ink), fade(ink, HINTS));
        let [strength, ..] = self.shade(Kind::Event, [0.0; 4]);
        self.shape(dim.named(Kind::Event.name(), strength));
        self.shape(Shape::new().upright().slab(event.sheet, fade(ink, 0.90 * come)));
        let strip = Rect::new(event.sheet.x, event.sheet.min_y(), event.sheet.w, TAPE * s);
        self.shape(tape(strip, accent, fade(ink, come)));
    }

    /// The kind of race with its icon, what a win pays, and the race's name.
    fn event_head(&mut self, card: &PartCard, icon: Option<MenuIcon>, event: &EventFrame, come: f32) {
        let (s, sizing) = (self.frame().scale(), self.frame().sizing());
        let (left, right) = (event.sheet.min_x() + PAD * s, event.sheet.max_x() - PAD * s);
        let mut x = left;
        if let Some(icon) = icon {
            let side = picture::SIZE * s;
            let tint = self.colour(keys::ACCENT, come);
            let mut image = Image::raw(icon.texture).with_uv(icon.uv).with_tint(tint);
            image.layout(self.cx(), Rect::new(x + side / 2.0, event.kind_y, side, side));
            self.add(image);
            x += side + 7.0 * s;
        }
        let mut end = right;
        for cash in &card.wallet {
            let y = event.kind_y - sizing.units(FACT_DROP) / 2.0;
            end -= self.fact_column(cash, (right, y), (FACT_DROP, CASH_SIZE), come) + 10.0 * s;
        }
        let kind = card.lines.first().cloned().unwrap_or_default().to_uppercase();
        let kind = Label::display(kind, KIND_SIZE).fitted((end - x).max(0.0), sizing).opacity(come);
        self.text(kind, (x, event.kind_y), Align::Left);
        let name = Label::stencil(card.name.to_uppercase(), NAME_SIZE).fitted(right - left, sizing).opacity(come);
        self.text(name, (left, event.name_y), Align::Left);
    }

    /// The route over `place`, the whole of it.
    fn event_map(&mut self, map: MenuIcon, place: Rect, come: f32) {
        if place.h <= 0.0 {
            return;
        }
        let (uv, filled) = across(map.uv, place.w / place.h);
        let mut image = Image::raw(map.texture).with_uv(uv).with_tint(fade([255; 4], come));
        image.layout(self.cx(), Rect { w: place.w * filled, ..place });
        self.add(image);
    }

    /// One of the answers.
    fn event_answer(&mut self, entry: &MenuEntry, selected: bool, rect: Rect, come: f32) {
        match selected {
            true => self.selection(rect),
            false => {
                let idle = self.colour(keys::TEXT, 0.09 * come);
                self.shape(Shape::new().slab(rect, idle));
            }
        }
        let (colour, alpha) = row_colour(entry, selected);
        let label = Label::display(entry.label.to_uppercase(), ANSWER_SIZE).colour(colour).opacity(alpha * come);
        self.text(label.fitted(rect.w * 0.88, self.frame().sizing()), (rect.x, rect.y), Align::Centre);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{ASPECT, built, list, text_at, texts};
    use super::*;
    use crate::ui::theme::{CarFact, ElementId, MenuStyle, MenuValue, PartRow};

    fn fact(name: &str, value: &str) -> CarFact {
        CarFact { name: name.into(), value: value.into(), short: false }
    }

    fn preview(selected: usize, facts: usize) -> MenuList {
        let card = PartCard {
            name: "Heritage heights".into(),
            lines: vec!["Sprint".into()],
            wallet: vec![fact("Win cash", "1,500")],
            price: (0..facts).map(|i| fact(&format!("Fact {i}"), "12:34.56")).collect(),
            map: Some(MenuIcon { texture: 0x1234, uv: [0.3, 0.3, 0.5, 0.5] }),
            ..PartCard::default()
        };
        let answer = |label: &str| MenuEntry {
            value: MenuValue::Part(PartRow { card: Some(Box::new(card.clone())), ..PartRow::default() }),
            icon: Some(MenuIcon { texture: 0x77, uv: [0.0, 0.0, 1.0, 1.0] }),
            ..MenuEntry::plain(label, true)
        };
        MenuList { entries: vec![answer("Accept"), answer("Decline")], ..list(MenuStyle::Event, selected) }
    }

    #[test]
    fn a_race_on_the_road_says_everything_the_original_does() {
        let nodes = built(ElementId::TrackSelect, preview(0, 6));
        let drawn = texts(&nodes);
        for text in ["SPRINT", "WIN CASH", "1,500", "HERITAGE HEIGHTS", "FACT 0", "FACT 5", "ACCEPT", "DECLINE"] {
            assert!(drawn.contains(&text), "{text:?} in {drawn:?}");
        }
        let at = |text: &str| text_at(&nodes, text).world.w_axis;
        assert!(at("HERITAGE HEIGHTS").y < at("FACT 0").y && at("FACT 0").y < at("FACT 3").y);
        assert!(at("FACT 3").y < at("ACCEPT").y && (at("ACCEPT").y - at("DECLINE").y).abs() < 1e-3);
    }

    #[test]
    fn the_sheet_leaves_the_car_in_view_and_fits_every_window() {
        for (aspect, text_size) in [(4.0 / 3.0, 1.0), (ASPECT, 1.0), (ASPECT, 1.3), (32.0 / 9.0, 1.0)] {
            let frame = MenuFrame::new(aspect, text_size);
            let event = EventFrame::of(&frame, 6);
            assert!(event.sheet.min_y() >= frame.safe().min_y() - 1e-3 && event.sheet.max_y() < frame.footer_y());
            assert!(event.sheet.max_x() <= frame.safe().max_x() + 1e-3);
            assert!(event.map.h > 40.0 && event.map.max_y() < event.facts_top);
            assert!(event.answers[0].max_x() < event.answers[1].min_x());
            assert!(aspect < 1.5 || event.sheet.min_x() > 60.0, "the middle of the window is free");
        }
    }

    #[test]
    fn a_click_lands_on_the_answer_that_is_drawn_there() {
        let page = preview(0, 4);
        let nodes = built(ElementId::TrackSelect, page.clone());
        for (row, text) in ["ACCEPT", "DECLINE"].into_iter().enumerate() {
            let at = text_at(&nodes, text).world.w_axis;
            assert_eq!(row_at(Vec2::new(at.x, at.y), &page, ASPECT, 1.0), Some(row), "{text}");
        }
        assert_eq!(row_at(Vec2::ZERO, &page, ASPECT, 1.0), None);
    }

    #[test]
    fn the_route_is_whole_and_keeps_its_shape() {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
        let (uv, filled) = across([0.3, 0.3, 0.5, 0.5], 2.0);
        assert!(near(uv[0], 0.2) && near(uv[2], 0.6) && near(filled, 1.0));
        let (uv, _) = across([0.0, 0.3, 0.2, 0.5], 2.0);
        assert!(near(uv[0], 0.0) && near(uv[2], 0.4), "at the edge of the city it goes on at the other side");
        let (uv, filled) = across([0.0, 0.0, 1.0, 1.0], 2.0);
        assert!(near(uv[2], 1.0) && near(filled, 0.5), "all of the city stands in the middle");
    }
}

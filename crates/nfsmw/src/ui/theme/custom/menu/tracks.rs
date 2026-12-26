//! The lists of races (`MenuStyle::Tracks`: the track select and the challenge series): the races as rows at the left,
//! and at the right the map of the selected one, tall, on a dark sheet. What is known of the race stands over the foot of
//! its map, where the picture runs out into the sheet. The view of the map moves from race to race by itself (the
//! screen's own zoom), so the sheet stays where it is. The pages behind the Blacklist that are about a rival show the
//! rival on the sheet in place of a map (`rival_sheet.rs`), and the ones about a place have a pin on the map.

use blackbox_ui::{Component, Image, Rect};
use glam::Vec2;

use super::dialog::wrap;
use super::layout::MenuFrame;
use super::{Align, Parts, shop};
use crate::ui::theme::custom::notify::icon::icon;
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Shape, clear, ease_out};
use crate::ui::theme::custom::text::{Label, size};
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{CarFact, MenuList, MenuValue, PartCard, PartMark};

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
pub(super) const FACTS: f32 = 38.0;
const FACT_DROP: f32 = 16.0;
const FACT_SIZE: f32 = 19.0;
const FACT_GAP: f32 = 26.0;
/// Facts too many for one row stand in this many columns.
pub(super) const COLUMNS: usize = 3;
/// How far the fade reaches over the text on it.
const FADE_OVER: f32 = 34.0;
/// The pin on the map of a place: its size, its line's, and how far it stands from the sheet's top as a share of the map.
const PIN: (f32, f32) = (17.0, 4.0);
const PIN_AT: f32 = 0.34;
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

/// The padlock over the map: in the middle of what the text, which covers `covered` of the sheet from its foot, leaves of
/// the map.
fn lock_place(sheet: Rect, map: f32, covered: f32, side: f32) -> Rect {
    let free = (sheet.h - covered).max(0.0);
    let side = side.min(0.8 * free);
    Rect::new(sheet.x, sheet.min_y() + (free / 2.0).min(0.38 * map), side, side)
}

/// The text on the sheet, wrapped to its width, and the room it takes from the sheet's foot upwards.
struct About {
    refusal: Vec<String>,
    lines: Vec<String>,
    /// The rows of facts, and whether they stand in columns.
    rows: usize,
    columns: bool,
    height: f32,
}

impl About {
    fn of(card: &PartCard, room: f32, frame: &MenuFrame) -> Self {
        let (s, sizing) = (frame.scale(), frame.sizing());
        let refusal = card.refusal.as_deref().map(|why| wrap(&why.replace('^', " "), room, sizing)).unwrap_or_default();
        let lines: Vec<String> = card.lines.iter().flat_map(|line| wrap(line, room, sizing)).collect();
        let across: f32 = card.price.iter().map(|fact| shop::fact_width(fact, FACT_SIZE, sizing) + FACT_GAP * s).sum();
        let columns = across - FACT_GAP * s > room;
        let rows = match columns {
            true => card.price.len().div_ceil(COLUMNS),
            false => usize::from(!card.price.is_empty()),
        };
        let text = (refusal.len() + lines.len()) as f32 * LINE_PITCH + rows as f32 * FACTS + NAME_ROOM;
        Self { refusal, lines, rows, columns, height: sizing.units(text) + 2.0 * PAD * s }
    }
}

impl Parts<'_, '_> {
    /// What stands beside the rows of a list of races.
    pub(super) fn track(&mut self, list: &MenuList) {
        let Some(card) = shop::card(list) else { return };
        self.wallet(&card.wallet);
        if let Some(rival) = &card.rival {
            self.rival_sheet(rival);
        }
        if card.name.is_empty() {
            return;
        }
        let Some(sheet) = sheet(&self.frame()) else { return };
        let mark = match &list.entries[list.selected].value {
            MenuValue::Part(row) => row.mark,
            _ => PartMark::None,
        };
        let come = ease_out(self.pace().open - 0.03, 0.20);
        let sheet = Rect { x: sheet.x + 26.0 * self.frame().scale() * (1.0 - come), ..sheet };
        let about = About::of(card, sheet.w - 2.0 * PAD * self.frame().scale(), &self.frame());
        self.track_map(card, mark, sheet, (about.height, come));
        self.track_facts(card, about, mark, sheet, come);
    }

    /// The sheet and the map on it.
    fn track_map(&mut self, card: &PartCard, mark: PartMark, sheet: Rect, (covered, come): (f32, f32)) {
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
            // A place is in the middle of its picture, which moves up until the text does not cover it.
            let rise = match card.pin {
                Some(_) => (0.5 - PIN_AT) * map.h / map.w * (v1 - v0),
                None => 0.0,
            };
            let uv = [u0, v0 + trim + rise, u1, v1 - trim + rise];
            let tint = fade([255; 4], shown * come);
            let mut image = Image::raw(picture.texture).with_uv(uv).with_tint(tint);
            image.layout(self.cx(), map);
            self.add(image);
        }
        let fading = (map.h * FADE).max(covered + FADE_OVER * s - (sheet.max_y() - map.max_y())).min(map.h);
        let foot = edges(map.min_x(), map.max_y() - fading, map.max_x(), map.max_y());
        let accent = self.colour(keys::ACCENT, come);
        let rule = Rect::new(sheet.min_x() + 26.0 * s, sheet.min_y(), 52.0 * s, 2.5 * s);
        self.shape(Shape::new().upright().down(foot, clear(ink), fade(ink, 0.96 * come)).slab(rule, accent));
        if locked {
            let colour = self.colour(keys::TEXT, 0.9 * come);
            let at = lock_place(sheet, map.h, covered, LOCK * s);
            self.add(icon("locked", at, colour, blackbox_ui::DEFAULT_Z));
        }
        if let Some(bearing) = card.pin.filter(|_| card.map.is_some() && !locked) {
            self.pin((map.x, map.min_y() + map.h * PIN_AT), bearing, come);
        }
    }

    /// The pin at `at` on a map: an arrow on a light of its own, pointing `bearing` degrees clockwise from up.
    fn pin(&mut self, at: (f32, f32), bearing: f32, come: f32) {
        let s = self.frame().scale();
        let (accent, ink) = (self.colour(keys::ACCENT, come), self.colour(keys::INK, 0.9 * come));
        self.shape(Shape::new().upright().light(at, (30.0 * s, 30.0 * s), fade(accent, 0.45)));
        let (sin, cos) = bearing.to_radians().sin_cos();
        let turned = |x: f32, y: f32| Vec2::new(at.0 + (x * cos - y * sin) * s, at.1 + (x * sin + y * cos) * s);
        let (long, wide) = PIN;
        for (grown, colour) in [(1.35, ink), (1.0, accent)] {
            // Two strokes that meet at the tip, as the arrow of the minimap.
            let (tip, back) = (turned(0.0, -long * 0.62 * grown), long * 0.55 * grown);
            let ends = [turned(-long * 0.55 * grown, back), turned(long * 0.55 * grown, back)];
            let arrow = ends.into_iter().fold(Shape::new().upright(), |shape, end| {
                shape.tile((tip + end) / 2.0, end - tip, wide * grown * s, colour)
            });
            self.shape(arrow);
        }
    }

    /// The race's name and what is known of it, from the sheet's foot upwards.
    fn track_facts(&mut self, card: &PartCard, about: About, mark: PartMark, sheet: Rect, come: f32) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let fresh = |age: f32| come.min(ease_out(age, 0.18));
        let facts_come = fresh(self.told("facts", &card.price));
        let lines_come = fresh(self.told("lines", (&about.refusal, &about.lines)));
        let come = fresh(self.told("name", (&card.name, mark)));
        let pad = PAD * s;
        let (left, right) = (sheet.min_x() + pad, sheet.max_x() - pad);
        let room = right - left;
        let mut y = sheet.max_y() - pad;
        if about.rows > 0 {
            y -= about.rows as f32 * sizing.units(FACTS);
            match about.columns {
                true => self.facts_grid(&card.price, (left, room, y), facts_come),
                false => {
                    let mut edge = right;
                    for fact in card.price.iter().rev() {
                        let at = (edge, y + sizing.units(9.0));
                        edge -= self.fact_column(fact, at, (FACT_DROP, FACT_SIZE), facts_come) + FACT_GAP * s;
                    }
                }
            }
            y -= 6.0 * s;
        }
        let pitch = sizing.units(LINE_PITCH);
        for (text, key) in [(about.refusal, keys::DANGER), (about.lines, keys::TEXT)] {
            for line in text.into_iter().rev() {
                y -= pitch;
                let label = Label::label(line, LINE_SIZE).colour(key).opacity(0.88 * lines_come);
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

    /// Facts in columns from `left`, `room` wide, the first row at `top`.
    pub(super) fn facts_grid(&mut self, facts: &[CarFact], (left, room, top): (f32, f32, f32), come: f32) {
        let sizing = self.frame().sizing();
        let width = room / COLUMNS as f32;
        for (i, fact) in facts.iter().enumerate() {
            let (row, column) = (i / COLUMNS, i % COLUMNS);
            let at = (left + column as f32 * width, top + row as f32 * sizing.units(FACTS) + sizing.units(9.0));
            let space = width - 8.0 * self.frame().scale();
            let name = Label::heading(fact.name.trim_end_matches(':').to_uppercase(), size::HEADING);
            self.text(name.fitted(space, sizing).opacity(come), at, Align::Left);
            let value = Label::numeric(fact.value.clone(), FACT_SIZE - 2.0).fitted(space, sizing).opacity(come);
            self.text(value, (at.0, at.1 + sizing.units(FACT_DROP)), Align::Left);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{ASPECT, built, list, tab_hints, text_at, texts};
    use super::*;
    use crate::ui::theme::{CarFact, ElementId, MenuEntry, MenuIcon, MenuStyle, PartRow, Tabs};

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
        let page = MenuList { title: "Circuit".into(), entries: vec![entry], ..list(MenuStyle::Tracks, 0) };
        let hints = Tabs::of(&page).map(tab_hints).unwrap_or_default();
        MenuList { hints, ..page }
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
    fn the_padlock_stays_over_the_text() {
        let mut list = page(PartMark::Locked, Some("Unlock this track^by beating Sonny."));
        let MenuValue::Part(row) = &mut list.entries[0].value else { panic!("a race") };
        let fact = |i: usize| CarFact { name: format!("Fact {i}:"), value: format!("{i}00,000 km/h"), short: false };
        row.card.as_mut().unwrap().price = (0..7).map(fact).collect();
        let nodes = built(ElementId::TrackSelect, list);
        assert!(texts(&nodes).contains(&"Unlock this track by beating Sonny."), "one line");
        let sheet = sheet(&MenuFrame::new(ASPECT, 1.0)).unwrap();
        let name = text_at(&nodes, "IRONWOOD ESTATES").world.w_axis.y;
        let covered = sheet.max_y() - name;
        for covered in [0.0, covered, sheet.h] {
            let lock = lock_place(sheet, sheet.h, covered, LOCK);
            assert!(lock.min_y() >= sheet.min_y() && lock.max_y() <= sheet.max_y() - covered, "{covered}");
        }
    }

    #[test]
    fn many_facts_stand_in_columns_under_the_name() {
        let mut list = page(PartMark::Won, None);
        let MenuValue::Part(row) = &mut list.entries[0].value else { panic!("a race") };
        let card = row.card.as_mut().unwrap();
        let fact = |i: usize| CarFact { name: format!("Fact {i}:"), value: format!("{i}00,000 km/h"), short: false };
        card.price = (0..7).map(fact).collect();
        let nodes = built(ElementId::TrackSelect, list);
        let at = |text: &str| text_at(&nodes, text).world.w_axis;
        assert!((at("FACT 0").y - at("FACT 2").y).abs() < 1e-3 && at("FACT 0").x < at("FACT 2").x);
        assert!((at("FACT 0").x - at("FACT 3").x).abs() < 1e-3 && at("FACT 0").y < at("FACT 3").y);
        assert!(at("IRONWOOD ESTATES").y < at("FACT 0").y);
        let sheet = sheet(&MenuFrame::new(ASPECT, 1.0)).unwrap();
        assert!(at("600,000 km/h").y < sheet.max_y());
    }

    #[test]
    fn a_place_has_a_pin_only_with_its_map() {
        let count = |map: bool| {
            let mut list = page(PartMark::None, None);
            let MenuValue::Part(row) = &mut list.entries[0].value else { panic!("a place") };
            let card = row.card.as_mut().unwrap();
            card.pin = Some(90.0);
            card.map = card.map.filter(|_| map);
            built(ElementId::TrackSelect, list).len()
        };
        assert!(count(true) > count(false) + 3);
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

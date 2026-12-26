//! The marker cards a beaten rival leaves (`MenuStyle::Cards`): a row of cards to turn over, with the prompt above them and
//! under them what the selected one is. A card not turned shows its kind; a turned one its marker, with a check in the
//! corner. The cards come up and turn in the time the original's package takes for it, which the screen's input waits for.
//! The same places serve the frontend's hit test ([`row_at`]).
//!
//! The entries that are no card tell where the shop has something new, at the right of the title: a heading, then a place
//! each with its picture. They stand there from the congratulations on, as the package's do.

use blackbox_ui::Rect;
use glam::Vec2;

use super::dialog::wrap;
use super::layout::MenuFrame;
use super::{Align, Parts};
use crate::ui::theme::custom::art;
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Shape, ease_back, ease_out};
use crate::ui::theme::custom::text::{Label, Sizing};
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{MenuEntry, MenuList, MenuValue, PartCard, PartMark, PartRow};

/// A card at scale 1, the gap between two, and how far the row's top is under the list's.
const CARD: (f32, f32) = (112.0, 150.0);
const GAP: f32 = 12.0;
const ROW_DOWN: f32 = 22.0;
/// The picture on a card: its side as a share of the card's width, and how far up from the card's middle it sits.
const PICTURE: f32 = 0.66;
const PICTURE_UP: f32 = 0.09;
/// The name at a card's foot, on as many lines as it takes: a line's pitch, and how far up from the foot their middle is.
const CAPTION: f32 = 11.0;
const CAPTION_PITCH: f32 = 12.5;
const CAPTION_UP: f32 = 26.0;
/// The selected card: how far it rises, and the width of its frame.
const LIFT: f32 = 6.0;
const FRAME: f32 = 2.0;
/// The check on a turned card.
const CHECK: f32 = 15.0;
/// The prompt over the row, and the name and the lines under it.
const PROMPT_SIZE: f32 = 14.0;
const NAME_SIZE: f32 = 23.0;
const NAME_DOWN: f32 = 25.0;
const LINE_SIZE: f32 = 13.0;
const LINE_PITCH: f32 = 18.0;
const LINES_DOWN: f32 = 47.0;
const LINES_WIDTH: f32 = 470.0;
/// What is new in the shop: the heading and how far it is over the title's middle, a place's picture and name under it, and
/// the gaps between a picture and its name, and between two places.
const NEWS_HEADING: f32 = 13.0;
const NEWS_UP: f32 = 11.0;
const NEWS_DOWN: f32 = 13.0;
const NEWS_PICTURE: f32 = 26.0;
const NEWS_NAME: f32 = 14.0;
const NEWS_GAPS: (f32, f32) = (5.0, 16.0);
/// How long after the page the first of them comes, how much later each next one does, and how long one takes, seconds.
const NEWS_FROM: f32 = 0.35;
const NEWS_STEP: f32 = 0.14;
const NEWS_SECS: f32 = 0.30;

/// When the first card comes up, how long after it each next one does, and how long a card takes to come round, seconds.
const DEAL_FROM: f32 = 0.567;
const DEAL_STEP: f32 = 0.333;
const DEAL_SECS: f32 = 0.5;
/// A turning card: how long each of its first half turns takes and how many there are, how long one takes after them, and
/// when it lies still.
const SLOW_TURN: f32 = 0.333;
const SLOW_TURNS: f32 = 4.0;
const FAST_TURN: f32 = 0.0833;
const TURN_SECS: f32 = 1.583;

/// How wide a card stands, as a share of its width, `age` seconds after it began to turn: the spin speeds up at the end.
fn turning(age: f32) -> f32 {
    let slow = SLOW_TURN * SLOW_TURNS;
    let halves = match age {
        age if age >= TURN_SECS => return 1.0,
        age if age < slow => age / SLOW_TURN,
        age => SLOW_TURNS + (age - slow) / FAST_TURN,
    };
    (std::f32::consts::PI * halves).cos().abs().max(0.02)
}

/// The card of an entry that has one.
fn card(entry: &MenuEntry) -> Option<&PartRow> {
    match &entry.value {
        MenuValue::Part(row) if row.part => Some(row),
        _ => None,
    }
}

/// The entries that tell what is new in the shop.
fn news(list: &MenuList) -> Vec<&MenuEntry> {
    list.entries.iter().filter(|entry| card(entry).is_none()).collect()
}

fn count(list: &MenuList) -> usize {
    list.entries.iter().filter_map(card).count()
}

/// What moves on when a card is selected or turned, for the menu's clock.
pub fn step_of(list: &MenuList) -> usize {
    let state = |row: &PartRow| match row.mark {
        PartMark::Turning => 1,
        PartMark::Done => 2,
        _ => 0,
    };
    let turned: usize = list.entries.iter().filter_map(card).map(state).sum();
    list.selected + turned * (list.entries.len() + 1)
}

/// The places of `count` cards in `frame`, from the left. They get smaller when the row would run past the safe area.
fn places(frame: &MenuFrame, count: usize) -> Vec<Rect> {
    let (s, left) = (frame.scale(), frame.plate_left());
    let gap = GAP * s;
    let n = count.max(1) as f32;
    let width = (CARD.0 * s).min((frame.safe().max_x() - left - gap * (n - 1.0)) / n);
    let height = width * CARD.1 / CARD.0;
    let y = frame.list_top() + ROW_DOWN * s + height / 2.0;
    (0..count).map(|i| Rect::new(left + width / 2.0 + i as f32 * (width + gap), y, width, height)).collect()
}

/// The card under a point of the screen, on a window `aspect` wide at `text_size`.
pub fn row_at(point: Vec2, list: &MenuList, aspect: f32, text_size: f32) -> Option<usize> {
    let places = places(&MenuFrame::new(aspect, text_size), count(list));
    places.iter().position(|place| place.contains(point.x, point.y))
}

/// The name of a card on lines no wider than `room`; at least one.
fn caption(name: &str, room: f32, sizing: Sizing) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in name.split_whitespace() {
        let line = lines.last_mut().expect("a line");
        let longer = match line.is_empty() {
            true => word.to_owned(),
            false => format!("{line} {word}"),
        };
        match line.is_empty() || Label::heading(longer.clone(), CAPTION).width(sizing) <= room {
            true => *line = longer,
            false => lines.push(word.to_owned()),
        }
    }
    lines
}

impl Parts<'_, '_> {
    pub(super) fn cards(&mut self, list: &MenuList) {
        let frame = self.frame();
        let s = frame.scale();
        self.backdrop(list.style, frame.row_right(true), true);
        self.title(&list.title);
        let shown = ease_out(self.pace().open - 0.06, 0.26);
        let prompt = Label::label(list.message.clone(), PROMPT_SIZE).colour(keys::TEXT).opacity(0.9 * shown);
        self.text(prompt, (frame.text_left(), frame.list_top() + 2.0 * s), Align::Left);
        self.news(&news(list));

        let places = places(&frame, count(list));
        for (i, (entry, place)) in list.entries.iter().zip(&places).enumerate() {
            let Some(row) = card(entry) else { continue };
            self.one_card(i, entry, row, i == list.selected, *place);
        }
        let selected = list.entries.get(list.selected).map(|entry| &entry.value);
        let Some(MenuValue::Part(PartRow { card: Some(said), .. })) = selected else {
            return self.footer(&list.hints);
        };
        let foot = places.first().map_or(frame.list_top(), Rect::max_y);
        self.said(said, foot);
        self.footer(&list.hints);
    }

    /// The heading and the places of `news`, against the right edge of the screen.
    fn news(&mut self, news: &[&MenuEntry]) {
        let Some((heading, places)) = news.split_first() else { return };
        let frame = self.frame();
        let (s, sizing, right) = (frame.scale(), frame.sizing(), frame.safe().max_x());
        // Not the page's own clock: that starts again when the cards come up, and these stay.
        let since = self.told("news", ()) - NEWS_FROM;
        let y = frame.title_y() - sizing.units(NEWS_UP);
        let heading = Label::label(heading.label.clone(), NEWS_HEADING).colour(keys::TEXT);
        self.lettered(heading.opacity(0.9 * ease_out(since, NEWS_SECS)), (right, y), Align::Right);

        let (side, y) = (sizing.units(NEWS_PICTURE), frame.title_y() + sizing.units(NEWS_DOWN));
        let mut x = right;
        for (i, place) in places.iter().enumerate().rev() {
            let come = ease_out(since - NEWS_STEP * (i + 1) as f32, NEWS_SECS);
            let name = Label::heading(place.label.to_uppercase(), NEWS_NAME).colour(keys::ACCENT).opacity(come);
            let width = name.width(sizing);
            let up = 6.0 * s * (1.0 - come);
            self.lettered(name, (x, y + up), Align::Right);
            x -= width + NEWS_GAPS.0 * s + side / 2.0;
            if let Some(icon) = place.icon {
                let picture = Rect::new(x, y + up, side, side);
                self.shape(Shape::new().upright().part_of(icon.texture, picture, icon.uv, [fade([255; 4], come); 4]));
            }
            x -= side / 2.0 + NEWS_GAPS.1 * s;
        }
    }

    /// The card number `i` over `place`.
    fn one_card(&mut self, i: usize, entry: &MenuEntry, row: &PartRow, selected: bool, place: Rect) {
        let frame = self.frame();
        let (s, sizing, pace) = (frame.scale(), frame.sizing(), self.pace());
        let turned = row.mark == PartMark::Done;
        // They are dealt from the left, each coming round to its front.
        let come = ease_out(pace.open - DEAL_FROM - DEAL_STEP * i as f32, DEAL_SECS);
        let front = match row.mark {
            PartMark::Turning => turning(pace.moved),
            _ => come.max(0.02),
        };
        let lift = match selected {
            true => LIFT * ease_back(pace.moved, 0.20),
            false => 0.0,
        };
        let at = Rect { y: place.y + (16.0 * (1.0 - come) - lift) * s, w: front * place.w, ..place };
        let strength = match (selected, turned, entry.enabled) {
            (true, ..) | (_, true, _) => 1.0,
            (_, _, true) => 0.72,
            (..) => 0.34,
        };
        let accent = self.colour(keys::ACCENT, come);
        let ground = self.colour(keys::INK, 0.86 * come);
        let sheen = self.colour(keys::TEXT, 0.09 * strength * come);
        let mut body = Shape::new().upright();
        if selected {
            body = body.light((at.x, at.y), (0.95 * at.w, 0.75 * at.h), fade(accent, 0.34));
        }
        body = body.slab(at, ground).down(at, sheen, fade(sheen, 0.0)).part_of(
            art::GRIT,
            at,
            [0.13 * i as f32, 0.1, 0.13 * i as f32 + 0.3, 0.5],
            [self.colour(keys::TEXT, 0.06 * come); 4],
        );
        let (x0, y0, x1, y1) = (at.min_x(), at.min_y(), at.max_x(), at.max_y());
        let w = (FRAME * s).min(at.w / 2.0);
        body = match selected {
            true => body
                .slab(edges(x0, y0, x1, y0 + w), accent)
                .slab(edges(x0, y1 - w, x1, y1), accent)
                .slab(edges(x0, y0 + w, x0 + w, y1 - w), accent)
                .slab(edges(x1 - w, y0 + w, x1, y1 - w), accent),
            false => body.slab(edges(x0, y1 - w, x1, y1), fade(accent, 0.55 * strength)),
        };
        let side = PICTURE * place.w;
        let picture = Rect::new(at.x, at.y - PICTURE_UP * at.h, front * side, side);
        if let Some(icon) = entry.icon {
            let tint = fade([255; 4], strength * come);
            body = body.part_of(icon.texture, picture, icon.uv, [tint; 4]);
        }
        if turned {
            let side = CHECK * s;
            let mark = Rect::new(x1 - w - 0.75 * side, y0 + w + 0.75 * side, side, side);
            body = body.texture(art::CHECK_EDGE, mark, ground).texture(art::CHECK, mark, accent);
        }
        self.shape(body);
        // The name goes away while the card is on its side.
        let strength = strength * ((front - 0.6) / 0.4).clamp(0.0, 1.0);
        let (room, pitch) = (place.w - 12.0 * s, sizing.units(CAPTION_PITCH));
        let lines = caption(&entry.label.to_uppercase(), room, sizing);
        let first = y1 - CAPTION_UP * s - (lines.len() - 1) as f32 * pitch / 2.0;
        for (i, line) in lines.into_iter().enumerate() {
            let line = Label::heading(line, CAPTION).colour(keys::TEXT).fitted(room, sizing).opacity(strength * come);
            self.text(line, (at.x, first + i as f32 * pitch), Align::Centre);
        }
    }

    /// What the selected card is, under the row that ends at `foot`.
    fn said(&mut self, card: &PartCard, foot: f32) {
        let frame = self.frame();
        let (s, sizing, left) = (frame.scale(), frame.sizing(), frame.text_left());
        let come = ease_out(self.told("name", (&card.name, &card.lines)).min(self.pace().open - 0.16), 0.20);
        let slide = 8.0 * s * (1.0 - come);
        let name = Label::display(card.name.to_uppercase(), NAME_SIZE).colour(keys::ACCENT).opacity(come);
        let name = name.fitted(frame.safe().max_x() - left, sizing);
        self.text(name, (left - slide, foot + sizing.units(NAME_DOWN)), Align::Left);
        let lines = card.lines.iter().flat_map(|line| wrap(line, LINES_WIDTH * s, sizing));
        for (i, line) in lines.enumerate() {
            let y = foot + sizing.units(LINES_DOWN + i as f32 * LINE_PITCH);
            let line = Label::label(line, LINE_SIZE).colour(keys::TEXT).opacity(0.9 * come);
            self.text(line, (left - slide, y), Align::Left);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{ASPECT, built, list, texts};
    use super::*;
    use crate::ui::theme::{ElementId, MenuIcon, MenuStyle};
    use blackbox_ui::NodeKind;

    fn entry(label: &str, mark: PartMark, said: Option<&str>) -> MenuEntry {
        let card =
            said.map(|line| Box::new(PartCard { name: label.into(), lines: vec![line.into()], ..PartCard::default() }));
        MenuEntry {
            value: MenuValue::Part(PartRow { part: true, mark, card, ..PartRow::default() }),
            icon: Some(MenuIcon { texture: 77, uv: [0.0, 0.0, 1.0, 1.0] }),
            ..MenuEntry::plain(label, true)
        }
    }

    fn page() -> MenuList {
        let entries = vec![
            entry("Bonus marker", PartMark::None, Some("It may be the pink slip.")),
            entry("Cash", PartMark::Done, None),
            entry("Visual marker", PartMark::None, None),
        ];
        MenuList { title: "Markers".into(), message: "Pick 1 marker".into(), entries, ..list(MenuStyle::Cards, 0) }
    }

    #[test]
    fn every_marker_has_a_card_and_the_selected_one_is_told() {
        let nodes = built(ElementId::RaceResults, page());
        let drawn = texts(&nodes);
        for text in ["MARKERS", "Pick 1 marker", "CASH", "BONUS MARKER", "It may be the pink slip."] {
            assert!(drawn.contains(&text), "{text:?} in {drawn:?}");
        }
        let of = |key: u32| {
            nodes.iter().filter(move |n| matches!(n.kind, NodeKind::Image { texture, .. } if texture == key))
        };
        assert_eq!((of(77).count(), of(art::CHECK).count()), (3, 1), "a picture each, one of them turned");
    }

    #[test]
    fn what_is_new_in_the_shop_is_told_before_the_cards_and_beside_them() {
        let place = |label: &str, texture: Option<u32>| MenuEntry {
            value: MenuValue::Part(PartRow::default()),
            icon: texture.map(|texture| MenuIcon { texture, uv: [0.0, 0.0, 1.0, 1.0] }),
            ..MenuEntry::plain(label, true)
        };
        let told = [place("New items unlocked in:", None), place("Cars", Some(81)), place("Visual", Some(82))];
        let early = MenuList { entries: told.to_vec(), ..page() };
        let late = MenuList { entries: page().entries.into_iter().chain(told).collect(), ..page() };
        for (list, cards) in [(early, 0), (late, 3)] {
            assert_eq!((count(&list), news(&list).len()), (cards, 3));
            let nodes = built(ElementId::RaceResults, list);
            let drawn = texts(&nodes);
            for text in ["New items unlocked in:", "CARS", "VISUAL"] {
                assert!(drawn.contains(&text), "{text:?} in {drawn:?}");
            }
            let pictures = |key: u32| {
                nodes.iter().filter(|n| matches!(n.kind, NodeKind::Image { texture, .. } if texture == key)).count()
            };
            assert_eq!((pictures(81), pictures(82), pictures(77)), (1, 1, cards));
        }
    }

    #[test]
    fn a_click_lands_on_the_card_it_is_over_and_a_long_row_stays_inside() {
        let frame = MenuFrame::new(ASPECT, 1.0);
        let at = places(&frame, 3);
        assert_eq!(row_at(Vec2::new(at[2].x, at[2].y), &page(), ASPECT, 1.0), Some(2));
        assert_eq!(row_at(Vec2::new(at[2].max_x() + 40.0, at[2].y), &page(), ASPECT, 1.0), None, "no fourth card");
        for (aspect, count) in [(ASPECT, 6), (4.0 / 3.0, 6)] {
            let frame = MenuFrame::new(aspect, 1.0);
            let last = places(&frame, count).pop().expect("a card");
            assert!(last.max_x() <= frame.safe().max_x() + 0.01, "{aspect}");
        }
    }

    #[test]
    fn a_long_name_goes_on_a_second_line_of_its_card() {
        let mut long = page();
        long.entries[0] = entry("Unique visual upgrades", PartMark::None, None);
        let nodes = built(ElementId::RaceResults, long);
        let drawn = texts(&nodes);
        assert!(drawn.contains(&"UPGRADES") && drawn.contains(&"UNIQUE VISUAL"), "{drawn:?}");
    }

    #[test]
    fn a_card_that_turns_and_one_that_has_turned_start_the_clock_as_a_move_does() {
        let of = |mark| {
            let mut list = page();
            list.entries[0] = entry("Pink slip", mark, None);
            step_of(&list)
        };
        let steps = [of(PartMark::None), of(PartMark::Turning), of(PartMark::Done)];
        assert!(steps[0] != steps[1] && steps[1] != steps[2] && steps[0] != steps[2], "{steps:?}");
    }

    #[test]
    fn a_turning_card_goes_round_seven_times_and_lies_face_up_at_the_end() {
        assert_eq!((turning(0.0), turning(TURN_SECS), turning(60.0)), (1.0, 1.0, 1.0));
        assert!(turning(SLOW_TURN / 2.0) < 0.05, "on its side halfway");
        assert!(turning(SLOW_TURN) > 0.99 && turning(TURN_SECS - 0.001) > 0.99, "no jump at a face");
        let widths: Vec<f32> = (0..1583).map(|ms| turning(ms as f32 / 1000.0)).collect();
        let on_side = widths.windows(3).filter(|w| w[1] <= w[0] && w[1] < w[2] && w[1] < 0.2).count();
        assert_eq!(on_side, 7);
    }

    #[test]
    fn no_card_and_no_words_are_drawn_during_the_congratulations() {
        let empty = MenuList { title: "Congratulations!".into(), entries: Vec::new(), ..page() };
        let nodes = built(ElementId::RaceResults, empty);
        let drawn = texts(&nodes);
        assert!(drawn.contains(&"CONGRATULATIONS!") && drawn.contains(&"Pick 1 marker"), "{drawn:?}");
        assert!(!nodes.iter().any(|n| matches!(n.kind, NodeKind::Image { texture: 77, .. })));
    }
}

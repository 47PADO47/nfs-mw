//! The colours of a paint page (`MenuStyle::Palette`) as a grid of swatches where the other pages have their rows. The
//! selected one stands out of the grid in a frame of the accent; the corner names it (`garage.rs`).
//!
//! A swatch is painted like the car would be: from the colour seen from the front to the one along the car's edges, with
//! the paint's own shine over it. Many paints share one body colour and differ only in these.
//!
//! A pictogram tells how a colour stands with the car, and a dot in the corner that the career has just unlocked it.

use blackbox_ui::{DEFAULT_Z, Rect};
use glam::Vec2;

use super::Parts;
use super::garage::frame_of;
use super::layout::MenuFrame;
use crate::ui::theme::custom::notify::icon::icon;
use crate::ui::theme::custom::shape::{Rgba, Shape, clear, ease_back, ease_out, mix};
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{MenuList, MenuValue, PartMark, PartRow};

/// How many colours stand beside each other, and how many rows of them show.
pub const COLUMNS: usize = 8;
const ROWS: usize = 11;
/// The distance between two swatches, along and down, and the gap between them.
const PITCH: (f32, f32) = (23.0, 18.5);
const GAP: f32 = 2.5;
/// How much the selected swatch grows, the width of its frame, and how long it takes.
const GROWN: f32 = 4.0;
const FRAME: f32 = 2.0;
const INNER: f32 = 1.0;
const GROW_SECS: f32 = 0.16;
/// The streak of the shine: its place above the middle, its width and height as shares of the swatch, and its alpha.
const STREAK: (f32, f32, f32) = (0.22, 0.86, 0.26);
const SHINE: f32 = 0.80;
/// From how much of the world on a paint counts as a mirror.
const MIRROR: f32 = 0.55;
/// The pictogram of a mark as a share of the swatch's height, and the smaller padlock, of which a grid can have many.
const MARK: f32 = 0.62;
const PADLOCK: f32 = 0.50;
/// The dot of a new colour: its side, the dark edge round it, and how far inside the swatch's corner its middle is.
const DOT: f32 = 3.0;
const DOT_EDGE: f32 = 0.8;
const DOT_IN: f32 = 3.0;
/// How long after the one before each row of swatches comes in.
const STAGGER: f32 = 0.018;

/// The first row shown: the grid turns over by the screenful.
fn first_row(list: &MenuList) -> usize {
    list.selected / COLUMNS / ROWS * ROWS
}

/// The place of the swatch `along` its row, `down` rows from the first shown one.
fn place(frame: &MenuFrame, along: usize, down: usize) -> Rect {
    let s = frame.scale();
    let pitch = (PITCH.0 * s, PITCH.1 * s);
    let x = frame.plate_left() + pitch.0 * (along as f32 + 0.5);
    let y = frame.list_top() + pitch.1 * (down as f32 + 0.5);
    Rect::new(x, y, pitch.0 - GAP * s, pitch.1 - GAP * s)
}

/// The colour under a point.
pub fn swatch_at(point: Vec2, list: &MenuList, aspect: f32, text_size: f32) -> Option<usize> {
    let frame = frame_of(list, aspect, text_size);
    let first = first_row(list) * COLUMNS;
    let on = |i: &usize| place(&frame, i % COLUMNS, i / COLUMNS).contains(point.x, point.y);
    (0..ROWS * COLUMNS).find(on).map(|i| first + i).filter(|i| *i < list.entries.len())
}

/// The colour that reads on `ground`.
fn over(ground: [u8; 3]) -> Rgba {
    let [r, g, b] = ground.map(f32::from);
    match 0.30 * r + 0.59 * g + 0.11 * b > 140.0 {
        true => [12, 13, 15, 255],
        false => [255; 4],
    }
}

/// The light on a swatch: `shine` on top of `facing`, as the car's own highlight adds to its paint.
fn lit(facing: [u8; 3], shine: [u8; 3]) -> Rgba {
    let [r, g, b] = std::array::from_fn(|i| facing[i].saturating_add(shine[i]));
    [r, g, b, 255]
}

impl Parts<'_, '_> {
    /// The grid, under the page's title and its tabs.
    pub(super) fn swatches(&mut self, list: &MenuList) {
        let frame = self.frame();
        self.garage_head(list);
        let first = first_row(list) * COLUMNS;
        for (i, entry) in list.entries.iter().enumerate().skip(first).take(ROWS * COLUMNS) {
            let MenuValue::Part(row) = &entry.value else { continue };
            let at = place(&frame, i % COLUMNS, (i - first) / COLUMNS);
            let come = ease_out(self.pace().open - 0.03 - ((i - first) / COLUMNS) as f32 * STAGGER, 0.20);
            if i != list.selected {
                self.swatch(at, row, come);
            }
        }
        if let Some((at, row)) = self.selected_swatch(list, first) {
            let s = frame.scale();
            let grown = GROWN * s * ease_back(self.pace().moved, GROW_SECS);
            let at = Rect::new(at.x, at.y, at.w + grown, at.h + grown);
            let framed = |by: f32| Rect::new(at.x, at.y, at.w + 2.0 * by * s, at.h + 2.0 * by * s);
            let (accent, ink) = (self.colour(keys::ACCENT, 1.0), self.colour(keys::INK, 1.0));
            let light = Shape::new().light((at.x, at.y), (at.w, 1.1 * at.h), fade(accent, 0.35));
            self.shape(light.slab(framed(FRAME + INNER), accent).slab(framed(INNER), ink));
            self.swatch(at, row, 1.0);
        }
        self.footer(&list.hints);
    }

    fn selected_swatch<'l>(&self, list: &'l MenuList, first: usize) -> Option<(Rect, &'l PartRow)> {
        let MenuValue::Part(row) = &list.entries.get(list.selected)?.value else { return None };
        let i = list.selected - first;
        Some((place(&self.frame(), i % COLUMNS, i / COLUMNS), row))
    }

    /// One swatch in the paint of `row`, with its marks.
    fn swatch(&mut self, at: Rect, row: &PartRow, come: f32) {
        let Some(facing) = row.colour else { return };
        let opaque = |[r, g, b]: [u8; 3]| fade([r, g, b, 255], come);
        let sheen = row.sheen.unwrap_or_default();
        let shape = match row.sheen {
            None => Shape::new().slab(at, opaque(facing)),
            Some(_) => {
                let shine = fade(lit(facing, sheen.shine), SHINE * come);
                let streak = Rect::new(at.x, at.y - STREAK.0 * at.h, STREAK.1 * at.w, STREAK.2 * at.h);
                Shape::new().shaded(at, [opaque(facing), opaque(sheen.edge)]).shaded(streak, [shine, fade(shine, 0.25)])
            }
        };
        self.shape(shape);
        if sheen.mirror > MIRROR {
            self.mirrored(at, opaque(facing));
        }
        let pictogram = match row.mark {
            PartMark::Installed => Some(("checkpoint", MARK)),
            PartMark::InCart => Some(("cart", MARK)),
            PartMark::Locked => Some(("locked", PADLOCK)),
            PartMark::None | PartMark::Won | PartMark::Done | PartMark::Turning => None,
        };
        if let Some((name, share)) = pictogram {
            let side = share * at.h;
            self.add(icon(name, Rect::new(at.x, at.y, side, side), fade(over(facing), come), DEFAULT_Z));
        }
        if row.new {
            self.new_dot(at, come);
        }
    }

    /// The dot at the top right of a colour the career has just unlocked. Its dark edge keeps it apart from any paint.
    fn new_dot(&mut self, at: Rect, come: f32) {
        let s = self.frame().scale();
        let dot = |side: f32| Rect::new(at.max_x() - DOT_IN * s, at.min_y() + DOT_IN * s, side * s, side * s);
        let (ink, accent) = (self.colour(keys::INK, come), self.colour(keys::ACCENT, come));
        self.shape(Shape::new().slab(dot(DOT + 2.0 * DOT_EDGE), ink).slab(dot(DOT), accent));
    }

    /// Chrome shows the sky over a dark horizon, in its own colour.
    fn mirrored(&mut self, at: Rect, own: Rgba) {
        let dark = |by: f32| mix(own, [0, 0, 0, own[3]], by);
        let bright = |by: f32| mix(own, [255, 255, 255, own[3]], by);
        let (top, middle, bottom) = (at.min_y(), at.y + 0.04 * at.h, at.max_y());
        let part = |from: f32, to: f32| Rect::new(at.x, (from + to) / 2.0, at.w, to - from);
        let shape = Shape::new()
            .upright()
            .down(part(top, middle), bright(0.18), bright(0.72))
            .down(part(middle, bottom), dark(0.62), own)
            .down(part(middle - 0.05 * at.h, middle + 0.05 * at.h), clear(dark(0.7)), dark(0.7));
        self.shape(shape);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{ASPECT, built, list, texts};
    use super::*;
    use crate::ui::theme::{ElementId, MenuEntry, MenuStyle, PartCard, PartRow, Sheen};

    fn frame(page: &MenuList) -> MenuFrame {
        frame_of(page, ASPECT, 1.0)
    }

    fn colours(count: usize, selected: usize) -> MenuList {
        let entry = |i: usize| {
            let row = PartRow { part: true, colour: Some([i as u8, 20, 30]), ..PartRow::default() };
            MenuEntry { value: MenuValue::Part(row), ..MenuEntry::plain("", true) }
        };
        MenuList { entries: (0..count).map(entry).collect(), ..list(MenuStyle::Palette, selected) }
    }

    #[test]
    fn a_press_lands_on_the_colour_drawn_there_also_past_the_first_screenful() {
        let on = |at: Rect| Vec2::new(at.x, at.y);
        let page = colours(100, 0);
        let frame = frame(&page);
        assert_eq!(swatch_at(on(place(&frame, 3, 2)), &page, ASPECT, 1.0), Some(2 * COLUMNS + 3));
        let last = colours(100, 95);
        assert_eq!(swatch_at(on(place(&frame, 0, 0)), &last, ASPECT, 1.0), Some(ROWS * COLUMNS));
        assert_eq!(swatch_at(on(place(&frame, 7, 1)), &last, ASPECT, 1.0), None, "past the last colour");
        assert_eq!(swatch_at(Vec2::new(200.0, 0.0), &page, ASPECT, 1.0), None, "the car");
    }

    #[test]
    fn every_colour_of_the_screenful_is_drawn() {
        let nodes = built(ElementId::Garage, colours(20, 4));
        for i in 0..20u8 {
            assert!(nodes.iter().any(|node| node.colour == [i, 20, 30, 255]), "colour {i}");
        }
    }

    #[test]
    fn a_locked_and_a_new_colour_are_marked() {
        let drawn = |mark, new| {
            let mut page = colours(4, 0);
            let MenuValue::Part(row) = &mut page.entries[2].value else { unreachable!() };
            (row.mark, row.new) = (mark, new);
            built(ElementId::Garage, page).len()
        };
        let plain = drawn(PartMark::None, false);
        assert!(drawn(PartMark::Locked, false) > plain);
        assert!(drawn(PartMark::None, true) > plain);
        assert!(drawn(PartMark::Installed, true) > drawn(PartMark::Installed, false));
    }

    #[test]
    fn the_corner_says_that_the_selected_colour_is_new() {
        let said = |selected| {
            let mut page = colours(4, selected);
            for (i, entry) in page.entries.iter_mut().enumerate() {
                let MenuValue::Part(row) = &mut entry.value else { unreachable!() };
                row.new = i == 2;
                row.card = (i == selected).then(|| Box::new(PartCard { name: "Red".into(), ..PartCard::default() }));
            }
            texts(&built(ElementId::Garage, page)).contains(&"NEW")
        };
        assert!(said(2));
        assert!(!said(1));
    }

    #[test]
    fn eighty_colours_fit_above_the_hints() {
        let frame = frame(&colours(80, 0));
        const { assert!(80 <= ROWS * COLUMNS) };
        assert!(place(&frame, 0, ROWS - 1).max_y() < frame.footer_y() - 12.0);
    }

    #[test]
    fn the_raised_colour_of_the_first_row_stays_off_the_tabs() {
        use super::super::tabs;
        use crate::input::Action;
        use crate::ui::prompts::Prompt;
        use crate::ui::theme::Tabs;
        let names = ["Gloss", "Metallic", "Custom"].map(String::from).to_vec();
        let key = |action| (Prompt::Key("Q".into()), action);
        let tabs_of = Tabs { names, open: 0, stops: false };
        let hints = tabs_of.hints([key(Action::MenuTriggerLeft), key(Action::MenuTriggerRight)]);
        let page = MenuList { hints, ..colours(80, 7) };
        let frame = frame(&page);
        let raised = place(&frame, 7, 0).min_y() - (GROWN / 2.0 + FRAME + INNER) * frame.scale();
        let lowest =
            tabs::row(&page.hints, &frame).unwrap().tabs.iter().map(|tab| tab.rect.max_y()).fold(f32::MIN, f32::max);
        assert!(raised > lowest + 5.0, "{raised} under {lowest}");
    }

    #[test]
    fn two_paints_of_one_colour_do_not_look_alike() {
        let paint = |sheen| {
            let row = PartRow { part: true, colour: Some([160, 60, 60]), sheen, ..PartRow::default() };
            let entry = MenuEntry { value: MenuValue::Part(row), ..MenuEntry::plain("", true) };
            let nodes = built(ElementId::Garage, MenuList { entries: vec![entry], ..list(MenuStyle::Palette, 0) });
            nodes.iter().map(|node| (node.colour, node.corner_colours)).collect::<Vec<_>>()
        };
        let sheen = |shine| Some(Sheen { edge: [24, 0, 73], shine, mirror: 0.2 });
        assert_ne!(paint(sheen([0, 255, 150])), paint(sheen([255, 0, 0])));
        assert!(paint(Some(Sheen { mirror: 1.0, ..Sheen::default() })).len() > paint(sheen([0; 3])).len());
    }
}

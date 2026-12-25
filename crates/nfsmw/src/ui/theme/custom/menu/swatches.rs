//! The colours of a paint page (`MenuStyle::Palette`) as a grid of swatches where the other pages have their rows. The
//! selected one stands out of the grid in a frame of the accent; the card beside the car names it (`shop.rs`).

use blackbox_ui::{DEFAULT_Z, Rect};
use glam::Vec2;

use super::Parts;
use super::layout::MenuFrame;
use crate::ui::theme::custom::notify::icon::icon;
use crate::ui::theme::custom::shape::{Rgba, Shape, ease_back, ease_out};
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{MenuList, MenuValue, PartMark};

/// How many colours stand beside each other, and how many rows of them show.
pub const COLUMNS: usize = 8;
const ROWS: usize = 11;
/// The distance between two swatches, along and down, and the gap between them.
const PITCH: (f32, f32) = (34.0, 27.0);
const GAP: f32 = 3.0;
/// How much the selected swatch grows, the width of its frame, and how long it takes.
const GROWN: f32 = 6.0;
const FRAME: f32 = 2.5;
const GROW_SECS: f32 = 0.16;
/// How long after the one before each row of swatches comes in.
const STAGGER: f32 = 0.018;

/// The first row shown: the grid turns over by the screenful.
fn first_row(list: &MenuList) -> usize {
    list.selected / COLUMNS / ROWS * ROWS
}

/// The place of the swatch `along` its row, `down` rows from the first shown one.
fn place(frame: &MenuFrame, along: usize, down: usize) -> Rect {
    let s = frame.scale();
    let pitch = (PITCH.0 * s, frame.pitch() * PITCH.1 / 30.0);
    let x = frame.plate_left() + pitch.0 * (along as f32 + 0.5);
    let y = frame.list_top() + pitch.1 * (down as f32 + 0.5);
    Rect::new(x, y, pitch.0 - GAP * s, pitch.1 - GAP * s)
}

/// The colour under a point.
pub fn swatch_at(point: Vec2, list: &MenuList, aspect: f32, text_size: f32) -> Option<usize> {
    let frame = MenuFrame::new(aspect, text_size);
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

impl Parts<'_, '_> {
    /// The grid, under the page's title and on its shade.
    pub(super) fn swatches(&mut self, list: &MenuList) {
        let frame = self.frame();
        self.backdrop(list.style, frame.row_right(false), false);
        self.title(&list.title);
        let first = first_row(list) * COLUMNS;
        for (i, entry) in list.entries.iter().enumerate().skip(first).take(ROWS * COLUMNS) {
            let MenuValue::Part(row) = &entry.value else { continue };
            let Some(rgb) = row.colour else { continue };
            let at = place(&frame, i % COLUMNS, (i - first) / COLUMNS);
            let come = ease_out(self.pace().open - 0.03 - ((i - first) / COLUMNS) as f32 * STAGGER, 0.20);
            if i != list.selected {
                self.swatch(at, rgb, row.mark, come);
            }
        }
        if let Some((at, rgb, mark)) = self.selected_swatch(list, first) {
            let s = frame.scale();
            let grown = GROWN * s * ease_back(self.pace().moved, GROW_SECS);
            let at = Rect::new(at.x, at.y, at.w + grown, at.h + grown);
            let framed = |by: f32| Rect::new(at.x, at.y, at.w + 2.0 * by * s, at.h + 2.0 * by * s);
            let (accent, ink) = (self.colour(keys::ACCENT, 1.0), self.colour(keys::INK, 1.0));
            let light = Shape::new().light((at.x, at.y), (at.w, 1.1 * at.h), fade(accent, 0.35));
            self.shape(light.slab(framed(FRAME + 1.5), accent).slab(framed(1.5), ink));
            self.swatch(at, rgb, mark, 1.0);
        }
        self.footer(&list.hints);
    }

    fn selected_swatch(&self, list: &MenuList, first: usize) -> Option<(Rect, [u8; 3], PartMark)> {
        let MenuValue::Part(row) = &list.entries.get(list.selected)?.value else { return None };
        let i = list.selected - first;
        Some((place(&self.frame(), i % COLUMNS, i / COLUMNS), row.colour?, row.mark))
    }

    /// One swatch, lit a little from above, with a mark when the car has the colour or the cart does.
    fn swatch(&mut self, at: Rect, rgb: [u8; 3], mark: PartMark, come: f32) {
        let [r, g, b] = rgb;
        let colour = fade([r, g, b, 255], come);
        self.shape(Shape::new().slab(at, colour));
        let pictogram = match mark {
            PartMark::Installed => "checkpoint",
            PartMark::InCart => "cart",
            PartMark::None | PartMark::Locked | PartMark::Won | PartMark::Done | PartMark::Turning => return,
        };
        let side = 0.55 * at.h;
        self.add(icon(pictogram, Rect::new(at.x, at.y, side, side), fade(over(rgb), come), DEFAULT_Z));
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{ASPECT, built, list};
    use super::*;
    use crate::ui::theme::{ElementId, MenuEntry, MenuStyle, PartRow};

    fn colours(count: usize, selected: usize) -> MenuList {
        let entry = |i: usize| {
            let row = PartRow { part: true, colour: Some([i as u8, 20, 30]), ..PartRow::default() };
            MenuEntry { value: MenuValue::Part(row), ..MenuEntry::plain("", true) }
        };
        MenuList { entries: (0..count).map(entry).collect(), ..list(MenuStyle::Palette, selected) }
    }

    #[test]
    fn a_press_lands_on_the_colour_drawn_there_also_past_the_first_screenful() {
        let frame = MenuFrame::new(ASPECT, 1.0);
        let on = |at: Rect| Vec2::new(at.x, at.y);
        let page = colours(100, 0);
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
    fn eighty_colours_fit_above_the_hints() {
        let frame = MenuFrame::new(ASPECT, 1.0);
        const { assert!(80 <= ROWS * COLUMNS) };
        assert!(place(&frame, 0, ROWS - 1).max_y() < frame.footer_y() - 12.0);
    }
}

//! A car's three bars, for the pages that show a car: a car select and the garage. A bar measured against another car,
//! or against the car without the part, colours the cells between the two and marks where the other one ends.

use blackbox_ui::Rect;

use super::{Align, Parts};
use crate::hud::game_word;
use crate::ui::theme::custom::shape::{Shape, ease_out};
use crate::ui::theme::custom::text::{Label, size};
use crate::ui::theme::custom::tokens::keys;

/// The distance between two bars, a bar's height and number of cells, and how far above it its name stands.
pub(super) const PITCH: f32 = 29.0;
const HEIGHT: f32 = 7.0;
const CELLS: usize = 24;
const GAP: f32 = 2.0;
const NAME_UP: f32 = 11.0;

/// The names of the bars, as the game's language names them, with the rating each shows. The order is the original's.
pub(super) const BARS: [(u32, &str, usize); 3] =
    [(0xD18D_600A, "Top speed", 0), (0x85EA_EBB1, "Acceleration", 2), (0x1B55_1A8C, "Handling", 1)];

impl Parts<'_, '_> {
    /// The bars at `ratings` under each other from `x`, `width` wide, the last one at `last`, measured `against` others.
    pub(super) fn car_bars(&mut self, (x, last, width): (f32, f32, f32), ratings: [f32; 3], against: Option<[f32; 3]>) {
        let sizing = self.frame().sizing();
        let pitch = sizing.units(PITCH);
        for (i, (label, english, rating)) in BARS.into_iter().enumerate() {
            let y = last - pitch * (BARS.len() - 1 - i) as f32;
            let open = ease_out(self.pace().open - 0.06 - i as f32 * 0.05, 0.40);
            let name = Label::heading(game_word(label, english).to_uppercase(), size::HEADING).opacity(open);
            self.text(name, (x, y - sizing.units(NAME_UP)), Align::Left);
            let other = against.map(|other| other[rating].clamp(0.0, 1.0));
            self.bar((x, y, width), ratings[rating] * open, other);
        }
    }

    /// One bar from `x`, `width` wide: its cells lit up to `value`. Measured `against` another car, the cells between
    /// the two say which is better and a mark stands where the other car's end.
    fn bar(&mut self, (x, y, width): (f32, f32, f32), value: f32, against: Option<f32>) {
        let s = self.frame().scale();
        let (height, gap) = (HEIGHT * s, GAP * s);
        let pitch = (width + gap) / CELLS as f32;
        let dim = self.colour(keys::TEXT, 0.16);
        let (lit, better, worse) =
            (self.colour(keys::TEXT, 1.0), self.colour(keys::SUCCESS, 1.0), self.colour(keys::DANGER, 0.75));
        let mut bar = Shape::new();
        for i in 0..CELLS {
            // The middle of the cell, along the bar.
            let along = (i as f32 + 0.5) / CELLS as f32;
            let other = against.unwrap_or(value);
            let colour = match (along <= value, along <= other) {
                (true, true) => lit,
                (true, false) => better,
                (false, true) => worse,
                (false, false) => dim,
            };
            bar = bar.slab(Rect::new(x + (i as f32 + 0.5) * pitch - gap / 2.0, y, pitch - gap, height), colour);
        }
        self.shape(bar);
        if let Some(other) = against {
            let mark = Rect::new(x + other * width, y, 2.0 * s, height + 7.0 * s);
            let colour = self.colour(keys::ACCENT, 1.0);
            self.shape(Shape::new().slab(mark, colour));
        }
    }
}

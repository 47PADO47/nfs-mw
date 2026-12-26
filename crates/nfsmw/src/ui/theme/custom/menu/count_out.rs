//! A results page that is counted out (`docs/specs/custom-hud/menus.md`, "Counting out"): each line lands with the picture
//! of what it pays for and a short light, a milestone's in the accent with a light that runs along it, and the figure takes a
//! small kick from each. When all of it is in, the figure is hit: it falls to its size in the accent, and the brush draws its
//! stroke under it.
//! The page's logic keeps the time ([`Tally`](crate::ui::theme::Tally)).

use blackbox_ui::{Component, Image, Rect};

use super::{Align, Parts};
use crate::ui::theme::custom::art;
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Shape, clear, deep, ease_back, ease_out};
use crate::ui::theme::custom::text::Label;
use crate::ui::theme::custom::tokens::{fade, keys, ramp};
use crate::ui::theme::{Count, MenuIcon};

/// How long a line takes to land, and the light on it to go; the light that runs along a milestone's line.
pub(super) const LAND: f32 = 0.18;
const LIGHT: f32 = 0.30;
const RUN: f32 = 0.42;
/// How large the figure is when it is hit, how long it falls, and its kick from a line.
const HIT: f32 = 0.24;
const FALL: f32 = 0.20;
const KICK: f32 = 0.045;
/// The stroke under the figure: how far it runs past it, its height, how far under the figure's middle, and how long it takes.
const STROKE: (f32, f32, f32, f32) = (30.0, 11.0, 29.0, 0.28);
/// The picture's height as a share of its line's, and how much larger a milestone's starts.
const ICON: f32 = 0.92;
const POP: f32 = 0.9;

impl Parts<'_, '_> {
    /// The figure as far as it is counted and has `come`, its left edge at `(left, y)`. `size` and `width` are those of the
    /// whole one. Returns how much wider the hit makes it, which what stands beside it gives way to.
    pub(super) fn total(&mut self, count: &Count, (size, width): (f32, f32), (left, y): (f32, f32), come: f32) -> f32 {
        let (s, sizing) = (self.frame().scale(), self.frame().sizing());
        let hit = count.tally.total_age();
        if hit >= 0.0 {
            let drawn = ease_out(hit, STROKE.3);
            let (from, whole) = (left - 8.0 * s, width + STROKE.0 * s);
            let height = sizing.units(STROKE.1);
            let top = y + sizing.units(STROKE.2) - height / 2.0;
            let stroke = edges(from, top, from + whole * drawn, top + height);
            let accent = self.colour(keys::ACCENT, 1.0);
            let ends = [accent, deep(accent), deep(accent), accent];
            self.shape(Shape::new().part_of(art::BRUSH, stroke, [0.0, 0.0, drawn, 1.0], ends));
            let bright = match self.reduces_flashes() {
                true => 0.12,
                false => 0.42,
            };
            let glow = self.colour(keys::ACCENT, bright * (1.0 - ease_out(hit, 2.0 * LIGHT)));
            self.shape(Shape::new().light((left + width / 2.0, y), (0.8 * width, sizing.units(52.0)), glow));
        }
        let key = match hit >= 0.0 {
            true => keys::ACCENT,
            false => keys::TEXT,
        };
        let large = match hit >= 0.0 {
            true => HIT * (1.0 - ease_out(hit, FALL)),
            false => KICK * (1.0 - ease_out(count.tally.last_landed(), FALL)),
        };
        let figure = Label::stencil(count.figure.clone(), size * (1.0 + large)).colour(key).opacity(come);
        self.text(figure, (left, y), Align::Left);
        match hit >= 0.0 {
            true => width * large,
            false => 0.0,
        }
    }

    /// The light on a line that landed `age` seconds ago; it runs along a milestone's.
    pub(super) fn landing(&mut self, row: Rect, age: f32, milestone: bool) {
        let soft = match self.reduces_flashes() {
            true => 0.35,
            false => 1.0,
        };
        let going = 1.0 - ramp(age, LIGHT);
        if going > 0.0 {
            let light = self.colour(keys::TEXT, 0.34 * soft * going * going);
            self.shape(Shape::new().shaded(row, [light, fade(light, 0.25)]));
        }
        let along = ramp(age - 0.5 * LAND, RUN);
        if !milestone || along <= 0.0 || along >= 1.0 {
            return;
        }
        let bright = self.colour(keys::ACCENT, 0.75 * soft * (std::f32::consts::PI * along).sin());
        let (reach, middle) = (0.22 * row.w, row.min_x() + along * row.w);
        let piece = |from: f32, to: f32| edges(from.max(row.min_x()), row.min_y(), to.min(row.max_x()), row.max_y());
        let light = Shape::new()
            .shaded(piece(middle - reach, middle), [clear(bright), bright])
            .shaded(piece(middle, middle + reach), [bright, clear(bright)]);
        self.shape(light);
    }

    /// The picture of what a line pays for, its middle at `(x, y)`. A milestone's falls to its size.
    pub(super) fn earned(&mut self, icon: MenuIcon, row: Rect, x: f32, (age, milestone): (f32, bool)) {
        let (key, from) = match milestone {
            true => (keys::ACCENT, POP),
            false => (keys::TEXT, 0.25 * POP),
        };
        let side = ICON * row.h * (1.0 + from * (1.0 - ease_back(age, 1.4 * LAND)));
        let tint = self.colour(key, ease_out(age, 0.6 * LAND));
        let mut image = Image::raw(icon.texture).with_uv(icon.uv).with_tint(tint);
        image.layout(self.cx(), Rect::new(x, row.y, side, side));
        self.add(image);
    }
}

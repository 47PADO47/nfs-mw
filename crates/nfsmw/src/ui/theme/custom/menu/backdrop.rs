//! What a menu stands on: the scene darkened towards the side the list is on, the page's title with its brush stroke,
//! and the slab under the selected row.
//!
//! - The shade is a pair of smooth gradients that lean with the rest of the look, so the car beside the list stays lit
//!   and no edge cuts through it. Behind a menu of places to go it is narrow, so the car has the picture; behind a page of
//!   settings it covers the rows and their values.
//! - The title is set in the stencil over a stroke of paint that is drawn from left to right as the page opens.
//! - The selected row is a slab of the accent, brighter where it starts. It glides to the row, lands with a little
//!   weight, and a light passes over it once.

use blackbox_ui::Rect;

use super::shade::Kind;
use super::{Align, Parts};
use crate::ui::theme::MenuStyle;
use crate::ui::theme::custom::art;
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Rgba, Shape, clear, deep, ease_back, ease_out, mix};
use crate::ui::theme::custom::text::{Label, size};
use crate::ui::theme::custom::tokens::{fade, keys};

/// The shade: its alpha behind a list, behind a page of settings (whose rows have a ground of their own), and over the whole scene behind the list and behind a frozen world.
const SHADE: f32 = 0.86;
const PAGE_SHADE: f32 = 0.62;
const SCENE: f32 = 0.0;
const FROZEN: f32 = 0.24;
const BOARD: f32 = 0.82;
/// How far past the rows the shade stays full, and how far it then takes to clear, at scale 1.
const SHADE_PAST: f32 = -10.0;
const SHADE_FADE: f32 = 200.0;
/// The same behind a list with no values, whose labels end well before its slab does.
const NARROW_PAST: f32 = -130.0;
const NARROW_FADE: f32 = 170.0;
/// The darkening along the bottom edge, under the hints, and along the top.
const FOOT_HEIGHT: f32 = 92.0;
const HEAD_HEIGHT: f32 = 60.0;
/// The brush stroke under the title: its height, how far it runs past the title, and its drop below the title's middle.
const STROKE_HEIGHT: f32 = 9.0;
const STROKE_PAST: f32 = 46.0;
const STROKE_DROP: f32 = 18.0;
/// The most a title may take of the content box's width.
const TITLE_ROOM: f32 = 0.62;
/// The shade behind the title, which may reach past the list's own into a bright sky: its alpha, how far above and under
/// the title's middle it goes, and how far past the title it takes to clear.
const TITLE_SHADE: f32 = 0.66;
const TITLE_UP: f32 = 34.0;
const TITLE_DOWN: f32 = 30.0;
const TITLE_CLEAR: f32 = 110.0;
/// The same behind the small title of a garage page, which stands on the shade of its head.
const SMALL_SHADE: f32 = 0.30;
/// The small block that leads a selected slab, and the gap after it.
const LEAD: f32 = 5.0;
const LEAD_GAP: f32 = 3.0;
/// How much of its length the slab has when a row's words count as on it: about where a word ends.
const UNDER_WORDS: f32 = 0.6;
/// The light that passes over a slab when it lands: how long it takes and how wide it is.
const GLINT_SECS: f32 = 0.42;
const GLINT: f32 = 30.0;

/// How the page's title comes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Come {
    /// Since when it does, seconds.
    pub open: f32,
    /// Its size now, 1 at rest.
    pub size: f32,
}

impl Come {
    /// It slides in as the page opens.
    pub fn plain(open: f32) -> Self {
        Self { open, size: 1.0 }
    }
}

impl Parts<'_, '_> {
    /// The shade behind a list whose rows end at `right` and have values or not (`wide`), in a menu of `style`.
    pub(super) fn backdrop(&mut self, style: MenuStyle, right: f32, wide: bool) {
        let frame = self.frame();
        let s = frame.scale();
        let window = frame.window();
        let ink = self.colour(keys::INK, 1.0);
        let scene = match style {
            MenuStyle::Pause | MenuStyle::Report => FROZEN,
            // In the safe house the board with the same names is behind them.
            MenuStyle::Blacklist | MenuStyle::Rival | MenuStyle::Cards => BOARD,
            _ => SCENE,
        };
        // The leaning edges start a little outside the window, so no corner of it is left bare.
        let left = window.min_x() - 60.0;
        let (alpha, past, reach) = match wide {
            true => (PAGE_SHADE, SHADE_PAST, SHADE_FADE),
            false => (SHADE, NARROW_PAST, NARROW_FADE),
        };
        // A page that follows another one goes on from where the dark was.
        let [strength, scene, alpha, full, reach] = self.shade(Kind::List, [scene, alpha, right + past * s, reach * s]);
        let open = full + reach;
        let (top, bottom) = (window.min_y(), window.max_y());
        let dark = fade(ink, alpha);
        let soft = fade(ink, alpha * 0.55);
        let middle = full + (open - full) * 0.45;
        let shade = Shape::new()
            .upright()
            .slab(window, fade(ink, scene))
            .down(edges(window.min_x(), top, window.max_x(), top + HEAD_HEIGHT * s), fade(ink, 0.55), clear(ink))
            .down(edges(window.min_x(), bottom - FOOT_HEIGHT * s, window.max_x(), bottom), clear(ink), fade(ink, 0.9));
        let list = Shape::new()
            .blend(edges(left, top, full, bottom), [dark; 4])
            .across(edges(full, top, middle, bottom), dark, soft)
            .across(edges(middle, top, open, bottom), soft, clear(ink))
            .part_of(
                art::GRIT,
                edges(left, top, middle, bottom),
                [0.0, 0.0, 1.0, 0.9],
                [[255, 255, 255, 13], [255, 255, 255, 4], [255, 255, 255, 4], [255, 255, 255, 13]],
            );
        self.shape(shade.and(list).named(Kind::List.name(), strength));
    }

    /// The page's title at `y`, with its brush stroke. Nothing for an empty title.
    pub(super) fn heading(&mut self, title: &str, y: f32) {
        self.heading_as(title, y, Come::plain(self.pace().open));
    }

    /// The same, coming as `come` says.
    pub(super) fn heading_as(&mut self, title: &str, y: f32, Come { open, size: grown }: Come) {
        if title.is_empty() {
            return;
        }
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let drawn = frame.drawn();
        let label = Label::stencil(title.to_uppercase(), size::MENU_TITLE * drawn);
        let label = label.fitted(frame.safe().w * TITLE_ROOM, sizing);
        let width = label.width(sizing);
        let left = frame.text_left();
        self.title_shade(left + width, y);
        let along = ease_out(open - 0.04, 0.20);
        let length = (width + STROKE_PAST * drawn * s) * along;
        let from = left - 10.0 * s;
        let height = sizing.units(STROKE_HEIGHT * drawn);
        let stroke = Rect::new(from + length / 2.0, y + sizing.units(STROKE_DROP * drawn), length, height);
        let accent = self.colour(keys::ACCENT, 1.0);
        let ends = [accent, deep(accent), deep(accent), accent];
        self.shape(Shape::new().part_of(art::BRUSH, stroke, [0.0, 0.0, along, 1.0], ends));
        let shown = ease_out(open - 0.03, 0.14);
        if grown != 1.0 {
            let label = Label::stencil(title.to_uppercase(), label.size() * grown);
            return self.text(label.opacity(shown), (left + width / 2.0, y), Align::Centre);
        }
        self.text(label.opacity(shown), (left - 26.0 * s * (1.0 - shown), y), Align::Left);
    }

    /// The shade behind a title that ends at `right`, clear at all its edges but the window's own.
    pub(super) fn title_shade(&mut self, right: f32, y: f32) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let drawn = frame.drawn();
        let alpha = match drawn < 1.0 {
            true => SMALL_SHADE,
            false => TITLE_SHADE,
        };
        let (left, open) = (frame.window().min_x(), right + TITLE_CLEAR * drawn * s);
        let (top, bottom) = (y - sizing.units(TITLE_UP * drawn), y + sizing.units(TITLE_DOWN * drawn));
        let ink = self.colour(keys::INK, alpha);
        let none = clear(ink);
        // The corners of a blend: top left, top right, bottom right, bottom left.
        let shade = Shape::new()
            .upright()
            .blend(edges(left, top, right, y), [none, none, ink, ink])
            .blend(edges(left, y, right, bottom), [ink, ink, none, none])
            .blend(edges(right, top, open, y), [none, none, none, ink])
            .blend(edges(right, y, open, bottom), [ink, none, none, none]);
        self.shape(shade);
    }

    /// The selected row's slab over `row`: the light behind it, the lead block, the slab, and the glint that crosses it
    /// after it lands.
    pub(super) fn selection(&mut self, row: Rect) {
        let s = self.frame().scale() * self.frame().drawn();
        let pace = self.pace();
        let accent = self.colour(keys::ACCENT, 1.0);
        let grown = ease_out(pace.open - 0.04, 0.17) * (0.95 + 0.05 * ease_back(pace.moved, 0.20));
        let width = row.w * grown;
        self.slab = (grown > UNDER_WORDS).then_some(row);
        let slab = Rect::new(row.min_x() + width / 2.0, row.y, width, row.h);
        let lead = Rect::new(row.min_x() - (LEAD_GAP + LEAD / 2.0) * s, row.y, LEAD * s, row.h);
        let light = Shape::new()
            .light((row.min_x() + 0.3 * width, row.y), (0.62 * width, 1.9 * row.h), fade(accent, 0.30))
            .slab(lead, fade(accent, (grown / UNDER_WORDS).min(1.0)))
            .shaded(slab, [mix(accent, [255; 4], 0.10), deep(accent)])
            .part_of(art::GRIT, slab, [0.0, 0.30, 0.9, 0.42], [fade(self.colour(keys::INK, 1.0), 0.45); 4]);
        self.shape(light);
        self.glint(slab, pace.moved.min(pace.open - 0.12));
    }

    /// A pale band crossing `slab`, `age` seconds after it landed.
    fn glint(&mut self, slab: Rect, age: f32) {
        if !(0.0..GLINT_SECS).contains(&age) {
            return;
        }
        let along = ease_out(age, GLINT_SECS);
        let band = (GLINT * self.frame().scale()).min(slab.w / 2.0);
        let x = slab.min_x() + band + (slab.w - 2.0 * band) * along;
        let bright = (std::f32::consts::PI * along).sin() * 0.55;
        let white = fade([255; 4], bright);
        let half = |from: f32, to: f32, ends: [Rgba; 2]| (edges(from, slab.min_y(), to, slab.max_y()), ends);
        let (rise, rise_ends) = half(x - band, x, [clear(white), white]);
        let (fall, fall_ends) = half(x, x + band, [white, clear(white)]);
        self.shape(Shape::new().across(rise, rise_ends[0], rise_ends[1]).across(fall, fall_ends[0], fall_ends[1]));
    }

    /// The slab the selection left behind, fading where it was.
    pub(super) fn afterglow(&mut self, row: Rect) {
        let left = 1.0 - ease_out(self.pace().moved, 0.26);
        if left <= 0.0 {
            return;
        }
        let accent = self.colour(keys::ACCENT, 0.32 * left);
        self.shape(Shape::new().shaded(row, [accent, clear(accent)]));
    }
}

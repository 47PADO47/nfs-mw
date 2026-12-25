//! The photo of a won race and of a speed trap (`MenuStyle::Photo`): the frozen world itself is the picture, lit by the
//! world (`scenes/world/photo_flash.rs`). A race's has the thin frame of a print round it and its figures at the bottom left; a
//! speed trap's is the police camera's, with its corner marks and the camera's name (the list's `message`). Without an entry
//! another page is over it, and only the frame is left.
//!
//! The page opens on the shutter's sound. A white flash hides the cut, the frame snaps in as it goes, and the title, its brush
//! stroke, the figure and the facts follow one after the other, all within a second. Nothing waits for them. What stays of a win is a
//! light that runs along the stroke now and then, and a little grain; the world moves its picture in slowly. Only the
//! text stands on a shade, so the picture keeps its light.

use blackbox_ui::Rect;

use super::{Align, Parts};
use crate::ui::theme::custom::art;
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Rgba, Shape, clear, deep, ease_back, ease_out};
use crate::ui::theme::custom::text::{Label, size};
use crate::ui::theme::custom::tokens::{fade, keys, ramp};
use crate::ui::theme::{Headline, MenuList, MenuValue};

/// The flash: how bright it is, how long it stays full and how long it takes to go; then the same with reduced flashes.
const FLASH: (f32, f32, f32) = (0.96, 0.04, 0.34);
const SOFT_FLASH: (f32, f32, f32) = (0.30, 0.0, 0.70);
/// When each part comes, seconds after the shutter: the frame, the title, its stroke, the figure, the facts and the time from one
/// fact to the next.
const FRAME_AT: f32 = 0.05;
const TITLE_AT: f32 = 0.16;
const STROKE_AT: f32 = 0.30;
const FIGURE_AT: f32 = 0.42;
const FACTS_AT: f32 = 0.54;
const FACT_STEP: f32 = 0.09;
/// How long one of them takes to land, and how much larger the title starts.
const LAND: f32 = 0.20;
const FALL: f32 = 0.45;
/// The print's frame: its width, its distance from the window's edge, and how far outside it starts, at scale 1.
const LINE: f32 = 1.6;
const INSET: f32 = 9.0;
const OUTSIDE: f32 = 22.0;
/// The police camera's corner marks: how long an arm is.
const CORNER: f32 = 26.0;
/// The shade in the corner of the text: how dark it is, how far over the footer line it reaches, and how far past the text it
/// takes to clear; the one under the prompts, along the whole edge.
const SHADE: (f32, f32, f32) = (0.80, 168.0, 150.0);
const FOOT: (f32, f32) = (0.62, 54.0);
/// The title of a win and its stroke: how far over the figure it stands, how far the stroke runs past it, how high the
/// stroke is and how far under the title's middle.
const TITLE: f32 = 1.22 * size::MENU_TITLE;
const TITLE_UP: f32 = 54.0;
const STROKE: (f32, f32, f32) = (62.0, 11.0, 22.0);
/// The light along the stroke: the wait for the first one, the time from one to the next, how long one runs and its width as
/// a share of the stroke.
const STREAK_AT: f32 = 1.2;
const STREAK_EVERY: f32 = 5.5;
const STREAK_SECS: f32 = 0.85;
const STREAK: f32 = 0.16;
/// The grain over a picture, and how often it changes in a second.
const GRAIN: f32 = 0.05;
const GRAIN_RATE: f32 = 12.0;
/// The figure: its size, what follows it, and how far over the footer line it stands; the line over it without a title.
const FIGURE: f32 = 50.0;
const OF: f32 = 21.0;
const FIGURE_UP: f32 = 47.0;
const LABEL_UP: f32 = 34.0;
/// A fact beside it: the name's size, the value's, and the gap before each.
const NAME: f32 = 11.0;
const VALUE: f32 = 21.0;
const FACT_GAP: f32 = 30.0;
/// The camera's name.
const CAMERA: f32 = 15.0;

/// How bright the flash is `open` seconds after the shutter.
fn flash(open: f32, soft: bool) -> f32 {
    let (bright, full, gone) = match soft {
        true => SOFT_FLASH,
        false => FLASH,
    };
    bright * (1.0 - ease_out(open - full, gone))
}

impl Parts<'_, '_> {
    pub(super) fn photo(&mut self, list: &MenuList) {
        let figure = list.entries.iter().find_map(|entry| match &entry.value {
            MenuValue::Headline(headline) => Some((entry.label.as_str(), headline)),
            _ => None,
        });
        match list.message.is_empty() {
            true => self.print(),
            false => self.camera(&list.message),
        }
        if let Some((label, headline)) = figure {
            self.figures(&list.title, label, headline);
        }
        self.footer(&list.hints);
        let flash = flash(self.pace().open, self.reduces_flashes());
        if flash > 0.0 {
            let window = self.frame().window();
            self.shape(Shape::new().upright().slab(window, fade([255; 4], flash)));
        }
    }

    /// The thin frame of a print, which snaps in from outside the window.
    fn print(&mut self) {
        let frame = self.frame();
        let (s, window) = (frame.scale(), frame.window());
        let age = self.pace().open - FRAME_AT;
        let inset = (INSET - OUTSIDE * (1.0 - ease_back(age, LAND))) * s;
        let pale = self.colour(keys::TEXT, 0.72 * ramp(age, 0.5 * LAND));
        let (x0, y0) = (window.min_x() + inset, window.min_y() + inset);
        let (x1, y1) = (window.max_x() - inset, window.max_y() - inset);
        let w = LINE * s;
        let frame = Shape::new()
            .upright()
            .slab(edges(x0, y0, x1, y0 + w), pale)
            .slab(edges(x0, y1 - w, x1, y1), pale)
            .slab(edges(x0, y0 + w, x0 + w, y1 - w), pale)
            .slab(edges(x1 - w, y0 + w, x1, y1 - w), pale);
        self.shape(frame);
    }

    /// A film's grain over the whole picture. It changes a few times a second, and stands still without motion.
    fn grain(&mut self, strength: f32) {
        let step = (self.pace().clock * GRAIN_RATE).floor();
        let at = |stride: f32| 0.3 * (step * stride).fract();
        let (u, v) = (at(0.37), at(0.61));
        let grain = self.colour(keys::TEXT, strength);
        let window = self.frame().window();
        self.shape(Shape::new().upright().part_of(art::GRIT, window, [u, v, u + 0.7, v + 0.7], [grain; 4]));
    }

    /// The police camera's look: its corner marks, a little grain and its name at the top right.
    fn camera(&mut self, name: &str) {
        self.grain(0.07);
        let frame = self.frame();
        let (s, safe) = (frame.scale(), frame.safe());
        let come = ramp(self.pace().open - FRAME_AT, LAND);
        let mut marks = Shape::new().upright();
        let (w, arm, pale) = (LINE * s, CORNER * s, self.colour(keys::TEXT, 0.8 * come));
        for (x, inward) in [(safe.min_x(), 1.0), (safe.max_x(), -1.0)] {
            for (y, down) in [(safe.min_y(), 1.0), (safe.max_y(), -1.0)] {
                let along = Rect::new(x + inward * arm / 2.0, y + down * w / 2.0, arm, w);
                let up = Rect::new(x + inward * w / 2.0, y + down * (arm + w) / 2.0, w, arm - w);
                marks = marks.slab(along, pale).slab(up, pale);
            }
        }
        self.shape(marks);
        let lines = name.split(['\n', '^']).map(str::trim).filter(|line| !line.is_empty());
        for (i, line) in lines.enumerate() {
            let y = safe.min_y() + (17.0 + 16.0 * i as f32) * s;
            let label = Label::heading(line.to_uppercase(), CAMERA).colour(keys::TEXT).opacity(come);
            self.text(label, (safe.max_x() - 14.0 * s, y), Align::Right);
        }
    }

    /// The heading, the figure large under it and the facts beside it.
    fn figures(&mut self, title: &str, label: &str, headline: &Headline) {
        let frame = self.frame();
        let (s, sizing, open) = (frame.scale(), frame.sizing(), self.pace().open);
        let (left, y) = (frame.text_left(), frame.footer_y() - sizing.units(FIGURE_UP));
        let come = ease_out(open - FIGURE_AT, LAND);
        let figure = Label::stencil(headline.figure.clone(), FIGURE).opacity(come);
        let of = Label::display(headline.of.to_uppercase(), OF).opacity(come);
        let of_x = left + figure.width(sizing) + 7.0 * s;
        let mut x = match headline.of.is_empty() {
            true => of_x,
            false => of_x + of.width(sizing),
        };
        let mut facts = Vec::with_capacity(headline.facts.len());
        for (i, (name, value)) in headline.facts.iter().enumerate() {
            let come = ease_out(open - FACTS_AT - FACT_STEP * i as f32, LAND);
            let name = Label::heading(name.to_uppercase(), NAME).opacity(come);
            let value = Label::display(value.clone(), VALUE).opacity(come);
            let width = name.width(sizing).max(value.width(sizing));
            x += FACT_GAP * s;
            facts.push((x, come, name, value));
            x += width;
        }
        self.corner_shade(x);
        if headline.won && !title.is_empty() {
            self.grain(GRAIN);
        }
        match title.is_empty() {
            true => {
                let come = ease_out(open - TITLE_AT, LAND);
                let label = Label::heading(label.to_uppercase(), CAMERA).colour(keys::ACCENT).opacity(come);
                self.text(label, (left, y - sizing.units(LABEL_UP)), Align::Left);
            }
            false => self.winner(title, y - sizing.units(TITLE_UP)),
        }
        let rise = sizing.units(9.0) * (1.0 - come);
        self.text(figure, (left, y + rise), Align::Left);
        if !headline.of.is_empty() {
            self.text(of, (of_x, y + sizing.units(9.0) + rise), Align::Left);
        }
        for (x, come, name, value) in facts {
            let bar = Rect::new(x - 0.45 * FACT_GAP * s, y + sizing.units(1.0), 1.5 * s, sizing.units(32.0) * come);
            let pale = self.colour(keys::TEXT, 0.28 * come);
            self.shape(Shape::new().upright().slab(bar, pale));
            let rise = sizing.units(9.0) * (1.0 - come);
            self.text(name, (x, y - sizing.units(10.0) + rise), Align::Left);
            self.text(value, (x, y + sizing.units(9.0) + rise), Align::Left);
        }
    }

    /// The shade behind the text in the corner, which ends past `right`, and the low one under the prompts. The rest of the
    /// picture is left as it is.
    fn corner_shade(&mut self, right: f32) {
        let frame = self.frame();
        let (s, sizing, window) = (frame.scale(), frame.sizing(), frame.window());
        let come = ramp(self.pace().open, TITLE_AT);
        let ink = self.colour(keys::INK, SHADE.0 * come);
        let (none, bottom) = (clear(ink), window.max_y());
        let top = frame.footer_y() - sizing.units(SHADE.1);
        let open = right + SHADE.2 * s;
        let foot = self.colour(keys::INK, FOOT.0 * come);
        // The corners of a blend: top left, top right, bottom right, bottom left.
        let shade = Shape::new()
            .upright()
            .blend(edges(window.min_x(), top, right, bottom), [none, none, ink, ink])
            .blend(edges(right, top, open, bottom), [none, none, none, ink])
            .down(edges(window.min_x(), bottom - FOOT.1 * s, window.max_x(), bottom), clear(foot), foot);
        self.shape(shade);
    }

    /// The title of a win at `y`: it falls to its size, and the brush draws its stroke as it lands.
    fn winner(&mut self, title: &str, y: f32) {
        let frame = self.frame();
        let (s, sizing, left) = (frame.scale(), frame.sizing(), frame.text_left());
        let open = self.pace().open;
        let title = title.to_uppercase();
        let width = Label::stencil(title.clone(), TITLE).width(sizing);
        self.title_shade(left + width, y);
        let drawn = ease_out(open - STROKE_AT, 0.30);
        let (from, whole) = (left - 10.0 * s, width + STROKE.0 * s);
        let height = sizing.units(STROKE.1);
        let stroke = edges(from, y + sizing.units(STROKE.2) - height / 2.0, from + whole, 0.0);
        let top = y + sizing.units(STROKE.2) - height / 2.0;
        let stroke = edges(from, top, from + whole * drawn, top + height);
        let accent = self.colour(keys::ACCENT, 1.0);
        let ends = [accent, deep(accent), deep(accent), accent];
        self.shape(Shape::new().part_of(art::BRUSH, stroke, [0.0, 0.0, drawn, 1.0], ends));
        self.streak(stroke);
        let age = open - TITLE_AT;
        let falling = 1.0 - ease_out(age, LAND);
        let label = Label::stencil(title, TITLE * (1.0 + FALL * falling)).opacity(ramp(age, 0.4 * LAND));
        self.text(label, (left, y), Align::Left);
    }

    /// The light that runs along the whole `stroke` now and then. It lights the paint alone, and does not run without motion.
    fn streak(&mut self, stroke: Rect) {
        let Some(along) = streak_at(self.pace().open).filter(|_| self.pace().clock > 0.0) else { return };
        let bright = fade([255; 4], 0.85 * (std::f32::consts::PI * along).sin());
        let mut light = Shape::new();
        let mut half = |from: f32, to: f32, [a, b]: [Rgba; 2]| {
            let (from, to) = (from.clamp(0.0, 1.0), to.clamp(0.0, 1.0));
            if to <= from {
                return;
            }
            let piece =
                edges(stroke.min_x() + from * stroke.w, stroke.min_y(), stroke.min_x() + to * stroke.w, stroke.max_y());
            light = std::mem::take(&mut light).part_of(art::BRUSH, piece, [from, 0.0, to, 1.0], [a, b, b, a]);
        };
        half(along - STREAK, along, [clear(bright), bright]);
        half(along, along + STREAK, [bright, clear(bright)]);
        self.shape(light);
    }
}

/// How far along the stroke the light is `open` seconds after the shutter, 0 to 1. `None` between two of them.
fn streak_at(open: f32) -> Option<f32> {
    let since = open - STREAK_AT;
    let age = since.rem_euclid(STREAK_EVERY);
    (since >= 0.0 && age < STREAK_SECS).then(|| age / STREAK_SECS)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{built, list, texts};
    use super::*;
    use crate::ui::theme::{ElementId, MenuEntry, MenuStyle};

    fn page(title: &str, camera: &str, headline: Headline) -> MenuList {
        let entry = MenuEntry { value: MenuValue::Headline(headline), ..MenuEntry::plain("Clocked in at", true) };
        MenuList { title: title.into(), message: camera.into(), entries: vec![entry], ..list(MenuStyle::Photo, 0) }
    }

    #[test]
    fn a_won_race_has_its_time_and_the_facts_beside_it() {
        let facts = vec![("Speed".into(), "252 KM/H".into()), ("Cash".into(), "1,200".into())];
        let nodes = built(
            ElementId::Photo,
            page("Winner", "", Headline { figure: "1:20.50".into(), facts, ..Headline::default() }),
        );
        let drawn = texts(&nodes);
        for text in ["WINNER", "1:20.50", "SPEED", "252 KM/H", "CASH", "1,200"] {
            assert!(drawn.contains(&text), "{text:?} in {drawn:?}");
        }
        assert!(!drawn.contains(&"CLOCKED IN AT"));
    }

    #[test]
    fn a_speed_trap_is_the_police_cameras() {
        let figure = Headline { figure: "210".into(), of: "km/h".into(), ..Headline::default() };
        let nodes = built(ElementId::Photo, page("", "Rockport Police^Vid cam 01", figure));
        let drawn = texts(&nodes);
        for text in ["ROCKPORT POLICE", "VID CAM 01", "CLOCKED IN AT", "210", "KM/H"] {
            assert!(drawn.contains(&text), "{text:?} in {drawn:?}");
        }
    }

    #[test]
    fn the_flash_is_over_in_half_a_second_and_soft_on_request() {
        assert!(flash(0.0, false) > 0.9 && flash(0.02, false) > 0.9);
        assert!(flash(0.2, false) < 0.25);
        assert_eq!((flash(0.4, false), flash(0.8, true)), (0.0, 0.0));
        let brightest = (0..80).map(|i| flash(i as f32 * 0.01, true)).fold(0.0, f32::max);
        assert!(brightest <= 0.30);
    }

    #[test]
    fn everything_stands_within_a_second() {
        let last = FACTS_AT + 2.0 * FACT_STEP + LAND;
        assert!(FRAME_AT < TITLE_AT && TITLE_AT < STROKE_AT && STROKE_AT < FIGURE_AT && FIGURE_AT < FACTS_AT);
        assert!(last < 1.0, "{last}");
    }

    #[test]
    fn the_light_runs_along_the_stroke_now_and_then() {
        assert_eq!(streak_at(0.5), None);
        assert_eq!(streak_at(STREAK_AT), Some(0.0));
        assert_eq!(streak_at(STREAK_AT + 2.0), None);
        assert!(streak_at(STREAK_AT + STREAK_EVERY + 0.4).is_some_and(|at| (0.4..0.6).contains(&at)));
    }

    #[test]
    fn under_another_page_only_the_frame_is_left() {
        let mut covered = page("Winner", "", Headline::default());
        covered.entries.clear();
        covered.hints.clear();
        let nodes = built(ElementId::Photo, covered);
        assert!(!nodes.is_empty() && texts(&nodes).is_empty());
    }
}

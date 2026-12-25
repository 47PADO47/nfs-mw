//! The photo of a won race and of a speed trap (`MenuStyle::Photo`): the frozen world itself is the picture. A race's has a
//! thin frame of a print round it and its figures at the bottom left; a speed trap's is the police camera's, with its corner
//! marks and the camera's name (the list's `message`). A flash lights it as it is taken. Without an entry another page is
//! over it, and only the frame is left.

use blackbox_ui::Rect;

use super::{Align, Parts};
use crate::ui::theme::custom::art;
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Shape, clear, ease_out};
use crate::ui::theme::custom::text::Label;
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{Headline, MenuList, MenuValue};

/// The print's frame: its width at scale 1.
const LINE: f32 = 1.6;
/// The police camera's corner marks: how long an arm is.
const CORNER: f32 = 26.0;
/// How dark the foot is, and how high that reaches.
const FOOT: (f32, f32) = (0.88, 190.0);
/// The figure: its size, what follows it, and how far over the footer line it stands; the heading over it.
const FIGURE: f32 = 50.0;
const OF: f32 = 21.0;
const FIGURE_UP: f32 = 47.0;
const LABEL_UP: f32 = 34.0;
const HEADING_UP: f32 = 48.0;
/// A fact beside it: the name's size, the value's, and the gap before each.
const NAME: f32 = 11.0;
const VALUE: f32 = 21.0;
const FACT_GAP: f32 = 30.0;
/// The camera's name.
const CAMERA: f32 = 15.0;
/// How long the flash takes to go, and how bright it starts.
const FLASH_SECS: f32 = 0.38;
const FLASH: f32 = 0.9;

impl Parts<'_, '_> {
    pub(super) fn photo(&mut self, list: &MenuList) {
        let frame = self.frame();
        let (s, window, open) = (frame.scale(), frame.window(), self.pace().open);
        let ink = self.colour(keys::INK, FOOT.0);
        let figure = list.entries.iter().find_map(|entry| match &entry.value {
            MenuValue::Headline(headline) => Some((entry.label.as_str(), headline)),
            _ => None,
        });
        if figure.is_some() {
            let foot = edges(window.min_x(), window.max_y() - FOOT.1 * s, window.max_x(), window.max_y());
            self.shape(Shape::new().upright().down(foot, clear(ink), ink));
        }
        match list.message.is_empty() {
            true => self.print(),
            false => self.camera(&list.message),
        }
        if let Some((label, headline)) = figure {
            self.figures(&list.title, label, headline);
        }
        self.footer(&list.hints);
        let left = 1.0 - ease_out(open, FLASH_SECS);
        if left > 0.0 {
            self.shape(Shape::new().upright().slab(window, fade([255; 4], FLASH * left)));
        }
    }

    /// The thin frame of a print, inside the window's edge.
    fn print(&mut self) {
        let frame = self.frame();
        let (s, safe) = (frame.scale(), frame.window());
        let inset = 9.0 * s;
        let (x0, y0, x1, y1) = (safe.min_x() + inset, safe.min_y() + inset, safe.max_x() - inset, safe.max_y() - inset);
        let (w, pale) = (LINE * s, self.colour(keys::TEXT, 0.72));
        let frame = Shape::new()
            .upright()
            .slab(edges(x0, y0, x1, y0 + w), pale)
            .slab(edges(x0, y1 - w, x1, y1), pale)
            .slab(edges(x0, y0 + w, x0 + w, y1 - w), pale)
            .slab(edges(x1 - w, y0 + w, x1, y1 - w), pale);
        self.shape(frame);
    }

    /// The police camera's look: its corner marks, a little grain and its name at the top right.
    fn camera(&mut self, name: &str) {
        let frame = self.frame();
        let (s, window, safe) = (frame.scale(), frame.window(), frame.safe());
        let grain = self.colour(keys::TEXT, 0.07);
        let mut marks = Shape::new().upright().part_of(art::GRIT, window, [0.0, 0.0, 0.7, 0.7], [grain; 4]);
        let (w, arm, pale) = (LINE * s, CORNER * s, self.colour(keys::TEXT, 0.8));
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
            let label = Label::heading(line.to_uppercase(), CAMERA).colour(keys::TEXT);
            self.text(label, (safe.max_x() - 14.0 * s, y), Align::Right);
        }
    }

    /// The heading, the figure large under it and the facts beside it.
    fn figures(&mut self, title: &str, label: &str, headline: &Headline) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let come = ease_out(self.pace().open - 0.16, 0.30);
        let (left, y) = (frame.text_left(), frame.footer_y() - sizing.units(FIGURE_UP));
        match title.is_empty() {
            true => {
                let label = Label::heading(label.to_uppercase(), CAMERA).colour(keys::ACCENT).opacity(come);
                self.text(label, (left, y - sizing.units(LABEL_UP)), Align::Left);
            }
            false => self.heading(title, y - sizing.units(HEADING_UP)),
        }
        let figure = Label::stencil(headline.figure.clone(), FIGURE).opacity(come);
        let mut x = left + figure.width(sizing) + 7.0 * s;
        self.text(figure, (left, y), Align::Left);
        if !headline.of.is_empty() {
            let of = Label::display(headline.of.to_uppercase(), OF).opacity(come);
            let width = of.width(sizing);
            self.text(of, (x, y + sizing.units(9.0)), Align::Left);
            x += width;
        }
        for (i, (name, value)) in headline.facts.iter().enumerate() {
            let come = ease_out(self.pace().open - 0.24 - 0.07 * i as f32, 0.28);
            x += FACT_GAP * s;
            let bar = Rect::new(x - 0.45 * FACT_GAP * s, y + sizing.units(1.0), 1.5 * s, sizing.units(32.0));
            let pale = self.colour(keys::TEXT, 0.28 * come);
            self.shape(Shape::new().upright().slab(bar, pale));
            let name = Label::heading(name.to_uppercase(), NAME).opacity(come);
            let value = Label::display(value.clone(), VALUE).opacity(come);
            let width = name.width(sizing).max(value.width(sizing));
            self.text(name, (x, y - sizing.units(10.0)), Align::Left);
            self.text(value, (x, y + sizing.units(9.0)), Align::Left);
            x += width;
        }
    }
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
    fn under_another_page_only_the_frame_is_left() {
        let mut covered = page("Winner", "", Headline::default());
        covered.entries.clear();
        covered.hints.clear();
        let nodes = built(ElementId::Photo, covered);
        assert!(!nodes.is_empty() && texts(&nodes).is_empty());
    }
}

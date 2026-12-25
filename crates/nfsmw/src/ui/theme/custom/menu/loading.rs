//! The loading screens (`MenuStyle::Loading`): a tip of the game on a dark ground, its picture tall at the right, and at
//! the bottom left the word with a light that runs along a row of segments. The load reports no progress, so the light
//! only says that the game is alive; with motion reduction it stands still.

use blackbox_ui::{Component, Image, Rect};

use super::dialog::wrap;
use super::{Align, Parts};
use crate::ui::theme::custom::art;
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Shape, clear, ease_out, mix};
use crate::ui::theme::custom::text::{Label, size};
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{MenuEntry, MenuList};

/// The picture: its height, how far it reaches below the window's bottom, and its width against its height.
const PICTURE: f32 = 470.0;
const SUNK: f32 = 26.0;
const PICTURE_ASPECT: f32 = 246.0 / 502.0;
/// The tip: how far above the middle its title stands, its size, and the pitch and the most width of its lines.
const TIP_UP: f32 = 62.0;
const TIP_SIZE: f32 = 30.0;
const LINE_DROP: f32 = 34.0;
const LINE_PITCH: f32 = 19.0;
const LINE_SIZE: f32 = 13.0;
const TIP_WIDTH: f32 = 380.0;
/// The running light: its segments, one's size and pitch, how far above the hints they stand, and its laps a second.
const SEGMENTS: usize = 24;
const SEGMENT: (f32, f32) = (9.0, 5.0);
const PITCH: f32 = 11.0;
const LIGHT_UP: f32 = 4.0;
const WORD_UP: f32 = 21.0;
const LAPS: f32 = 0.75;
/// How much of the row the light and its tail take.
const TAIL: f32 = 0.45;

/// How bright the segment `along` the row (0 to 1) is at `clock`: the light's head is 1, its tail falls to 0 behind it.
fn brightness(along: f32, clock: f32) -> f32 {
    let head = (clock * LAPS).rem_euclid(1.0) * (1.0 + TAIL);
    let behind = head - along;
    match (0.0..TAIL).contains(&behind) {
        true => 1.0 - behind / TAIL,
        false => 0.0,
    }
}

impl Parts<'_, '_> {
    pub(super) fn loading(&mut self, list: &MenuList) {
        let frame = self.frame();
        let (s, window) = (frame.scale(), frame.window());
        let (ink, accent) = (self.colour(keys::INK, 1.0), self.colour(keys::ACCENT, 1.0));
        let ground = mix(ink, accent, 0.05);
        self.shape(Shape::new().upright().slab(window, fade(ink, 1.0)).across(window, ink, ground));
        if let Some(tip) = list.entries.first() {
            self.tip(tip, &list.message);
        }
        let left = frame.text_left();
        let y = frame.footer_y() - frame.sizing().units(LIGHT_UP);
        let come = ease_out(self.pace().open, 0.3);
        // The prompt takes the light's place once the game waits for the player.
        if !list.hints.is_empty() {
            self.footer(&list.hints);
            return;
        }
        let word = Label::stencil(list.title.to_uppercase(), size::MENU_ROW).opacity(come);
        self.text(word, (left, y - frame.sizing().units(WORD_UP)), Align::Left);
        let idle = self.colour(keys::TEXT, 0.12 * come);
        let mut light = Shape::new();
        for i in 0..SEGMENTS {
            let lit = brightness(i as f32 / SEGMENTS as f32, self.pace().clock);
            let at = Rect::new(left + (i as f32 * PITCH + SEGMENT.0 / 2.0) * s, y, SEGMENT.0 * s, SEGMENT.1 * s);
            light = light.slab(at, mix(idle, fade(accent, come), lit));
        }
        self.shape(light);
    }

    /// The tip: its picture, its title over a stroke of paint, and its text.
    fn tip(&mut self, tip: &MenuEntry, text: &str) {
        let frame = self.frame();
        let (s, sizing, window) = (frame.scale(), frame.sizing(), frame.window());
        let come = ease_out(self.pace().open - 0.05, 0.45);
        let height = PICTURE * s;
        let width = height * PICTURE_ASPECT;
        let bottom = window.max_y() + SUNK * s;
        let x = frame.safe().max_x() - width * 0.62 + 24.0 * s * (1.0 - come);
        let (accent, ink) = (self.colour(keys::ACCENT, 1.0), self.colour(keys::INK, 1.0));
        self.shape(Shape::new().light((x, window.y), (width * 1.5, height * 0.6), fade(accent, 0.16 * come)));
        if let Some(icon) = tip.icon {
            let mut picture = Image::raw(icon.texture).with_uv(icon.uv).with_tint(fade([255; 4], come));
            picture.layout(self.cx(), Rect::new(x, bottom - height / 2.0, width, height));
            self.add(picture);
        }
        let foot = edges(window.min_x(), window.max_y() - 90.0 * s, window.max_x(), window.max_y());
        self.shape(Shape::new().upright().down(foot, clear(ink), fade(ink, 0.9)));

        let left = frame.text_left();
        let room = (x - width / 2.0 - left - 16.0 * s).min(TIP_WIDTH * s).max(0.0);
        let y = window.y - sizing.units(TIP_UP);
        let title = Label::display(tip.label.to_uppercase(), TIP_SIZE).fitted(room, sizing).opacity(come);
        let length = (title.width(sizing) + 30.0 * s) * ease_out(self.pace().open - 0.10, 0.40);
        let stroke = Rect::new(left - 8.0 * s + length / 2.0, y + sizing.units(19.0), length, sizing.units(8.0));
        self.shape(Shape::new().part_of(art::BRUSH, stroke, [0.0, 0.0, 1.0, 1.0], [accent; 4]));
        self.text(title, (left, y), Align::Left);
        for (i, line) in wrap(text, room, sizing).into_iter().enumerate() {
            let y = y + sizing.units(LINE_DROP + (i as f32 + 0.5) * LINE_PITCH);
            let line = Label::label(line, LINE_SIZE).colour(keys::TEXT).opacity(0.86 * come);
            self.text(line, (left, y), Align::Left);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{ASPECT, built, list, texts};
    use super::*;
    use crate::ui::theme::{ElementId, MenuIcon, MenuStyle};
    use blackbox_ui::NodeKind;

    fn page(aspect: f32) -> MenuList {
        let icon = Some(MenuIcon { texture: 77, uv: [0.0, 0.0, 1.0, 1.0] });
        MenuList {
            title: "Loading".into(),
            message: "Use cooldown spots to lose the police.^They are marked on the map.".into(),
            entries: vec![MenuEntry { icon, ..MenuEntry::plain("Hiding spots", true) }],
            hints: Vec::new(),
            aspect,
            ..list(MenuStyle::Loading, 0)
        }
    }

    #[test]
    fn a_tip_stands_beside_its_picture_over_the_word() {
        let nodes = built(ElementId::Loading, page(ASPECT));
        let drawn = texts(&nodes);
        assert!(drawn.contains(&"HIDING SPOTS") && drawn.contains(&"LOADING"), "{drawn:?}");
        assert!(drawn.contains(&"They are marked on the map."), "{drawn:?}");
        let pictures = nodes.iter().filter(|n| matches!(n.kind, NodeKind::Image { texture: 77, .. })).count();
        assert_eq!(pictures, 1);
    }

    #[test]
    fn the_word_makes_way_for_the_prompt() {
        let waiting = MenuList { hints: super::super::tests::hints(), ..page(ASPECT) };
        let nodes = built(ElementId::Loading, waiting);
        assert!(!texts(&nodes).contains(&"LOADING"));
    }

    #[test]
    fn the_light_runs_along_the_row_and_leaves_it() {
        let lit = |clock: f32| (0..SEGMENTS).filter(|i| brightness(*i as f32 / SEGMENTS as f32, clock) > 0.0).count();
        assert!(lit(0.4) > lit(0.05), "it comes in");
        assert!(brightness(0.2, 0.25) > 0.0 && brightness(0.9, 0.25) == 0.0, "nothing ahead of it");
    }
}

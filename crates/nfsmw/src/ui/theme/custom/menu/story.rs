//! The pages that tell something and wait (`MenuStyle::Story`: a region that opens, the end of the career) and the title
//! screen (`MenuStyle::Splash`): the game's own picture over the whole window, and the words in this look's type where the
//! picture is darkest.

use blackbox_ui::{Component, Image, Rect};

use super::dialog::wrap;
use super::{Align, Parts};
use crate::ui::theme::custom::art;
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Shape, clear, deep, ease_out};
use crate::ui::theme::custom::text::{Label, Role, Sizing};
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{MenuIcon, MenuList};

/// The shape the game shows its full pictures in: the packages lay them out 900 by 480.
pub(super) const COVER_ASPECT: f32 = 900.0 / 480.0;
/// How much a story's picture grows while the page is up, and how long that takes.
const GROWTH: f32 = 0.04;
const GROWTH_SECS: f32 = 10.0;
/// The words: their size, their lines' pitch and the most width, and how far over the footer line they end.
const WORDS: f32 = 17.0;
const PITCH: f32 = 24.0;
const WIDTH: f32 = 470.0;
const WORDS_UP: f32 = 38.0;
const TITLE_UP: f32 = 34.0;
/// What `wrap` measures at.
const MEASURED: f32 = 13.0;
/// The game's logo: its width over its height, its width on a story's last page, and on the title screen its width and
/// where its middle is over the picture, which leaves room for it there.
const LOGO_ASPECT: f32 = 548.0 / 216.0;
const LOGO_WIDTH: f32 = 430.0;
const SPLASH_LOGO: (f32, f32, f32) = (548.0, 102.0, -160.0);
/// The title screen's prompt: its size, how far over the footer line it stands, and how long it takes to breathe in and out.
const PROMPT: f32 = 27.0;
const PROMPT_UP: f32 = 34.0;
const BREATH: f32 = 2.2;
const NOTICE: f32 = 10.5;

/// `text` cut into lines no wider than `room` at the size of a story's words.
fn lines(text: &str, room: f32, sizing: Sizing) -> Vec<String> {
    wrap(text, room * MEASURED / WORDS, sizing).into_iter().filter(|line| !line.is_empty()).collect()
}

impl Parts<'_, '_> {
    pub(super) fn story(&mut self, list: &MenuList) {
        let frame = self.frame();
        let (s, sizing, window, pace) = (frame.scale(), frame.sizing(), frame.window(), self.pace());
        let ink = self.colour(keys::INK, 1.0);
        self.shape(Shape::new().upright().slab(window, fade(ink, 1.0)));
        let come = ease_out(pace.open, 0.5);
        let told = !list.message.is_empty();
        if let Some(picture) = list.entries.first().and_then(|entry| entry.icon) {
            let strength = match told {
                true => 1.0,
                false => 0.45,
            };
            self.cover(picture, strength * come, 1.0 + GROWTH * (pace.open / GROWTH_SECS).min(1.0));
        }
        let (left, foot) = (frame.text_left(), frame.footer_y() - sizing.units(WORDS_UP));
        if told {
            let words = lines(&list.message, WIDTH * s, sizing);
            let first = foot - (words.len().max(1) - 1) as f32 * sizing.units(PITCH);
            let title = first - sizing.units(PITCH / 2.0 + TITLE_UP);
            let dark = fade(ink, 0.90 * come);
            let top = title - sizing.units(74.0);
            let (x0, x1) = (window.min_x(), window.max_x());
            let shade = Shape::new()
                .upright()
                .down(edges(x0, top, x1, first), clear(dark), dark)
                .slab(edges(x0, first, x1, window.max_y()), dark);
            self.shape(shade);
            self.heading(&list.title, title);
            for (i, line) in words.into_iter().enumerate() {
                let come = ease_out(pace.open.min(pace.moved) - 0.10 - 0.06 * i as f32, 0.40);
                let line = Label::new(Role::Label, line, WORDS).opacity(come);
                self.text(line, (left, first + i as f32 * sizing.units(PITCH)), Align::Left);
            }
        }
        if !told && let Some(logo) = list.entries.get(1).and_then(|entry| entry.icon) {
            let come = ease_out(pace.open.min(pace.moved), 0.6);
            let width = LOGO_WIDTH * s * (0.96 + 0.04 * come);
            self.plain(logo, Rect::new(window.x, window.y - 14.0 * s, width, width / LOGO_ASPECT), come);
        }
        self.footer(&list.hints);
        // The page goes dark as it is left.
        if list.scroll > 0.0 {
            self.shape(Shape::new().upright().slab(window, fade(ink, list.scroll.min(1.0))));
        }
    }

    pub(super) fn splash(&mut self, list: &MenuList) {
        let frame = self.frame();
        let (s, sizing, window, pace) = (frame.scale(), frame.sizing(), frame.window(), self.pace());
        let ink = self.colour(keys::INK, 1.0);
        self.shape(Shape::new().upright().slab(window, ink));
        let come = ease_out(pace.open, 0.6);
        let pictures: Vec<MenuIcon> = list.entries.iter().filter_map(|entry| entry.icon).collect();
        let mut over = 1.0;
        if let Some(picture) = pictures.first() {
            over = self.cover(*picture, come, 1.0);
        }
        let foot = edges(window.min_x(), window.max_y() - 118.0 * s, window.max_x(), window.max_y());
        self.shape(Shape::new().upright().down(foot, clear(ink), fade(ink, 0.92)));
        if let Some(logo) = pictures.get(1) {
            let (width, x, y) = SPLASH_LOGO;
            let width = width * over;
            self.plain(*logo, Rect::new(window.x + x * over, window.y + y * over, width, width / LOGO_ASPECT), come);
        }
        let notice = Label::label(list.message.clone(), NOTICE).colour(keys::TEXT_SECONDARY).opacity(come);
        self.text(notice, (window.x, frame.footer_y()), Align::Centre);
        let taken = list.entries.get(list.selected).filter(|entry| !entry.label.is_empty());
        let Some(prompt) = taken else { return };
        // The prompt comes once the game takes the button, on a stroke of paint, and breathes.
        let come = ease_out(pace.moved, 0.35);
        let breath = 0.5 + 0.5 * (std::f32::consts::TAU * pace.clock / BREATH).cos();
        let label = Label::stencil(prompt.label.to_uppercase(), PROMPT);
        let y = frame.footer_y() - sizing.units(PROMPT_UP);
        let length = (label.width(sizing) + 60.0 * s) * come;
        let left = window.x - (label.width(sizing) + 60.0 * s) / 2.0;
        let stroke = Rect::new(left + length / 2.0, y + sizing.units(14.0), length, sizing.units(8.0));
        let accent = self.colour(keys::ACCENT, 1.0);
        self.shape(Shape::new().part_of(
            art::BRUSH,
            stroke,
            [0.0, 0.0, come, 1.0],
            [accent, deep(accent), deep(accent), accent],
        ));
        self.text(label.opacity(come * (0.62 + 0.38 * breath)), (window.x, y), Align::Centre);
    }

    /// `picture` over the whole window, cut where the window has another shape than it, `grow` times as large. How much
    /// larger than in its own package it stands.
    fn cover(&mut self, picture: MenuIcon, alpha: f32, grow: f32) -> f32 {
        let window = self.frame().window();
        let height = window.h.max(window.w / COVER_ASPECT) * grow;
        self.plain(picture, Rect::new(window.x, window.y, height * COVER_ASPECT, height), alpha);
        height / window.h
    }

    /// `picture` over `rect` as it is.
    pub(super) fn plain(&mut self, picture: MenuIcon, rect: Rect, alpha: f32) {
        let mut image = Image::raw(picture.texture).with_uv(picture.uv).with_tint(fade([255; 4], alpha));
        image.layout(self.cx(), rect);
        self.add(image);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{ASPECT, built, list, text_at, texts};
    use super::*;
    use crate::ui::theme::{ElementId, MenuEntry, MenuStyle};
    use blackbox_ui::{NodeKind, UiNode};

    fn picture(texture: u32) -> MenuEntry {
        MenuEntry { icon: Some(MenuIcon { texture, uv: [0.0, 0.0, 1.0, 1.0] }), ..MenuEntry::plain("", true) }
    }

    fn page(style: MenuStyle, title: &str, message: &str) -> MenuList {
        MenuList {
            title: title.into(),
            message: message.into(),
            entries: vec![picture(77), picture(78)],
            ..list(style, 0)
        }
    }

    fn of(nodes: &[UiNode], key: u32) -> Vec<&UiNode> {
        nodes.iter().filter(|n| matches!(n.kind, NodeKind::Image { texture, .. } if texture == key)).collect()
    }

    #[test]
    fn a_story_is_told_over_its_picture_and_ends_on_the_logo() {
        let nodes =
            built(ElementId::RegionUnlock, page(MenuStyle::Story, "Congratulations", "You are the best.^Again."));
        let drawn = texts(&nodes);
        for text in ["CONGRATULATIONS", "You are the best.", "Again."] {
            assert!(drawn.contains(&text), "{text:?} in {drawn:?}");
        }
        let y = |text: &str| text_at(&nodes, text).world.w_axis.y;
        assert!(y("CONGRATULATIONS") < y("You are the best.") && y("You are the best.") < y("Again."));
        assert_eq!((of(&nodes, 77).len(), of(&nodes, 78).len()), (1, 0));
        let nodes = built(ElementId::RegionUnlock, page(MenuStyle::Story, "Congratulations", ""));
        assert_eq!((of(&nodes, 77).len(), of(&nodes, 78).len()), (1, 1));
        assert!(!texts(&nodes).contains(&"CONGRATULATIONS"));
    }

    #[test]
    fn the_picture_covers_every_window() {
        for aspect in [4.0 / 3.0, ASPECT, 21.0 / 9.0] {
            let nodes = built(ElementId::RegionUnlock, MenuList { aspect, ..page(MenuStyle::Story, "", "Words") });
            let cover = of(&nodes, 77)[0];
            let window = super::super::layout::MenuFrame::new(aspect, 1.0).window();
            assert!(cover.size.x >= window.w - 0.01 && cover.size.y >= window.h - 0.01, "{aspect}");
        }
    }

    #[test]
    fn the_title_screen_asks_for_the_button_only_once_it_is_taken() {
        let nodes = built(ElementId::Loading, page(MenuStyle::Splash, "", "All rights reserved"));
        assert_eq!(texts(&nodes), ["All rights reserved"]);
        let mut taken = page(MenuStyle::Splash, "", "All rights reserved");
        taken.entries.push(MenuEntry::plain("Press Start", true));
        taken.selected = 2;
        let nodes = built(ElementId::Loading, taken);
        assert!(texts(&nodes).contains(&"PRESS START"));
    }
}

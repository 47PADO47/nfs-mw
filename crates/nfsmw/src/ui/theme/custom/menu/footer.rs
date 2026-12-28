//! The footer's hints at the bottom right of the content box: each hint's keys from the live bindings (a controller
//! glyph, or the key's name on a pale cap), then what it does. The hints are laid out from the right edge, so the last
//! one ends at the safe area's edge, or inside the line round a photo. The same places serve the frontend's hit test ([`hint_at`]).

use blackbox_ui::{Component, Image, LayoutCx, Rect};
use glam::Vec2;

use super::layout::MenuFrame;
use super::pace::Pace;
use super::{Align, Parts};
use crate::input::Action;
use crate::ui::input_icons::ATLAS;
use crate::ui::prompts::Prompt;
use crate::ui::theme::custom::shape::Shape;
use crate::ui::theme::custom::text::{Label, Role};
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{HintPlace, MenuHint};

/// A hint's text size, and a key cap's.
const HINT_SIZE: f32 = 12.5;
const KEY_SIZE: f32 = 13.0;
/// A controller glyph's size, and a key cap's height and the room each side of its text, at scale 1.
const GLYPH: f32 = 20.0;
const KEY_HEIGHT: f32 = 16.0;
const KEY_PAD: f32 = 7.0;
/// The space between two keys, between the keys and the label, and between two hints, at scale 1.
const KEY_GAP: f32 = 4.0;
const LABEL_GAP: f32 = 7.0;
const HINT_GAP: f32 = 20.0;
/// A key cap's alpha.
const KEY_ALPHA: f32 = 0.94;

/// One key of a hint: where it is drawn, and what it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct KeySpot {
    pub rect: Rect,
    pub prompt: Prompt,
}

/// One footer hint: its keys, where its label starts, and the area a click presses.
#[derive(Clone, Debug, PartialEq)]
pub struct HintSpot {
    pub keys: Vec<KeySpot>,
    pub label_x: f32,
    pub area: Rect,
}

/// How wide one key of a hint is.
fn key_width(prompt: &Prompt, frame: &MenuFrame) -> f32 {
    let s = frame.scale();
    match prompt {
        Prompt::Icon(_) => GLYPH * s,
        Prompt::Key(name) => Role::Display.width(&name.to_uppercase(), KEY_SIZE, frame.sizing()) + 2.0 * KEY_PAD * s,
    }
}

/// How wide and how high one key is drawn.
pub(super) fn key_size(prompt: &Prompt, frame: &MenuFrame) -> (f32, f32) {
    let height = match prompt {
        Prompt::Icon(_) => GLYPH,
        Prompt::Key(_) => KEY_HEIGHT,
    };
    (key_width(prompt, frame), height * frame.scale())
}

/// The hints of the foot. A page's tabs are hints too, and stand over its rows (`tabs.rs`).
fn of_the_foot(hints: &[MenuHint]) -> impl Iterator<Item = &MenuHint> {
    hints.iter().filter(|hint| hint.place == HintPlace::Foot)
}

/// What a hint says, in spaced capitals.
fn hint_text(hint: &MenuHint) -> Label {
    Label::heading(hint.label.to_uppercase(), HINT_SIZE).colour(keys::TEXT)
}

/// How wide a whole hint is: its keys, the gaps and its label.
fn hint_width(hint: &MenuHint, frame: &MenuFrame) -> f32 {
    let s = frame.scale();
    let keys: f32 = hint.keys.iter().map(|prompt| key_width(prompt, frame) + KEY_GAP * s).sum();
    keys - KEY_GAP * s + LABEL_GAP * s + hint_text(hint).width(frame.sizing())
}

/// Lays the hints of the foot out along its line, the last one ending at the frame's right end for them.
pub fn hint_spots(hints: &[MenuHint], frame: &MenuFrame) -> Vec<HintSpot> {
    let s = frame.scale();
    let y = frame.footer_y();
    let count = of_the_foot(hints).count();
    let total: f32 = of_the_foot(hints).map(|hint| hint_width(hint, frame)).sum::<f32>()
        + HINT_GAP * s * count.saturating_sub(1) as f32;
    let mut x = frame.foot_right() - total;
    let mut spots = Vec::with_capacity(count);
    for hint in of_the_foot(hints) {
        let start = x;
        let mut keys = Vec::with_capacity(hint.keys.len());
        for prompt in &hint.keys {
            let (width, height) = key_size(prompt, frame);
            keys.push(KeySpot { rect: Rect::new(x + width / 2.0, y, width, height), prompt: prompt.clone() });
            x += width + KEY_GAP * s;
        }
        let label_x = x - KEY_GAP * s + LABEL_GAP * s;
        let end = label_x + hint_text(hint).width(frame.sizing());
        let area = Rect::new((start + end) / 2.0, y, end - start + 4.0 * s, (KEY_HEIGHT + 6.0) * s);
        spots.push(HintSpot { keys, label_x, area });
        x = end + HINT_GAP * s;
    }
    spots
}

/// The hint under a point of the screen whose click presses an action, on a page with `frame`.
pub fn hint_at(hints: &[MenuHint], point: Vec2, frame: &MenuFrame) -> Option<Action> {
    let spots = hint_spots(hints, frame);
    of_the_foot(hints)
        .zip(&spots)
        .find(|(_, spot)| spot.area.contains(point.x, point.y))
        .and_then(|(hint, _)| hint.action)
}

/// The hints along the footer line of `frame`, as parts laid out against `cx`: the menus' footer, for a screen that is
/// not a menu list (the full-screen map, `custom/full_map`).
pub fn footer_parts(hints: &[MenuHint], frame: MenuFrame, cx: &LayoutCx<'_>) -> Vec<Box<dyn Component>> {
    let mut parts = Parts::new(cx, frame, Pace::REST);
    parts.footer(hints);
    parts.finish()
}

impl Parts<'_, '_> {
    /// The hints along the footer line.
    pub(super) fn footer(&mut self, hints: &[MenuHint]) {
        let frame = self.frame();
        for (hint, spot) in of_the_foot(hints).zip(hint_spots(hints, &frame)) {
            for key in &spot.keys {
                self.key(key, 1.0);
            }
            self.text(hint_text(hint), (spot.label_x, spot.area.y), Align::Left);
        }
    }

    /// One key: the controller's glyph, or the key's name in ink on a pale leaning cap, at `shown` of its alpha.
    pub(super) fn key(&mut self, key: &KeySpot, shown: f32) {
        match &key.prompt {
            Prompt::Icon(glyph) => {
                let mut image = Image::raw(ATLAS).with_uv(glyph.uv()).with_tint(fade([255; 4], shown));
                image.layout(self.cx(), key.rect);
                self.add(image);
            }
            Prompt::Key(name) => {
                let cap = self.colour(keys::TEXT, KEY_ALPHA * shown);
                self.shape(Shape::new().slab(key.rect, cap));
                let label = Label::display(name.to_uppercase(), KEY_SIZE).colour(keys::INK).opacity(shown);
                self.text(label, (key.rect.x, key.rect.y), Align::Centre);
            }
        }
    }
}

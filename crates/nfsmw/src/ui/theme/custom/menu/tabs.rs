//! The views a page is divided into (families of spoilers, finishes of paint, the regions of a race list), as a row of
//! tabs under the title. The open one is a chip of the accent that glides from tab to tab; at both ends stand the keys
//! that go through them, as the player has them bound, and the key that was pressed moves with the chip. A click on a tab
//! opens it, a click on a key does what the key does.
//!
//! Tabs that do not all fit show the open one with its neighbours; the keys at the ends say that there are more. The row
//! has no count of its own: the only one on a page is the list's (`list.rs`), right of the last key.

use blackbox_ui::{Component, LayoutCx, Rect, SlotId};
use glam::Vec2;

use super::footer::KeySpot;
use super::layout::MenuFrame;
use super::pace::Pace;
use super::{Align, GlideCell, Parts, glide};
use crate::input::Action;
use crate::ui::prompts::Prompt;
use crate::ui::theme::custom::shape::{Shape, deep, ease_out};
use crate::ui::theme::custom::text::Label;
use crate::ui::theme::custom::tokens::keys;
use crate::ui::theme::{HintPlace, MenuHint};

/// What a press on the first of the tabs lands on; the next ones follow. No page has this many rows.
pub const FIRST_TAB: usize = 100_000;

/// A tab's height, its text's size and the room at each side of it, and the gap between two.
const HEIGHT: f32 = 17.0;
const SIZE: f32 = 12.5;
const PAD: f32 = 8.0;
const GAP: f32 = 2.0;
/// The room a key takes, which is a controller glyph's: a wider cap goes on outwards. And the gap after it.
const KEY: f32 = 20.0;
const KEY_GAP: f32 = 6.0;
/// The bar under the tabs, a key with nothing further, and a tab that is not open.
const GROUND: f32 = 0.46;
const DEAD: f32 = 0.28;
const IDLE: f32 = 0.80;
/// How far a pressed key moves, and for how long.
const PUSH: f32 = 3.5;
const PUSH_SECS: f32 = 0.20;
/// The tracks of the chip and the clock of the tabs, past the slot's own and those of its bars.
const TRACKS: u32 = 0x5000;

/// Where one tab stands: which it is, and its chip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tab {
    pub index: usize,
    pub rect: Rect,
}

/// The row of tabs of a page.
#[derive(Clone, Debug, PartialEq)]
pub struct TabRow {
    /// The keys to the tab before and after, each with whether there is one.
    pub keys: [(KeySpot, bool); 2],
    pub tabs: Vec<Tab>,
    pub open: usize,
    pub count: usize,
}

fn tab_label(name: &str) -> Label {
    Label::display(name.to_uppercase(), SIZE)
}

/// Whether `list` has tabs.
pub(super) fn shown(hints: &[MenuHint]) -> bool {
    hints.iter().any(|hint| matches!(hint.place, HintPlace::Tab { .. }))
}

/// The y of the title of a page with these `hints`: higher over a row of tabs.
pub(super) fn title_y(hints: &[MenuHint], frame: &MenuFrame) -> f32 {
    match shown(hints) {
        true => frame.title_over_tabs(),
        false => frame.title_y(),
    }
}

/// The tabs of `hints` that show in `room`, each with its width: all of them, or the open one and as many beside it as fit.
fn window(widths: &[f32], open: usize, gap: f32, room: f32) -> std::ops::Range<usize> {
    let (mut first, mut last) = (open, open);
    let mut taken = widths[open];
    loop {
        let after = widths.get(last + 1).filter(|width| taken + gap + **width <= room);
        if let Some(width) = after {
            taken += gap + width;
            last += 1;
        }
        let before = first.checked_sub(1).map(|i| widths[i]).filter(|width| taken + gap + width <= room);
        if let Some(width) = before {
            taken += gap + width;
            first -= 1;
        }
        if after.is_none() && before.is_none() {
            return first..last + 1;
        }
    }
}

/// The key at the start (`at` 0) or the end (1) of the tabs among `hints`: what it shows, its size, and whether there is a
/// tab that way.
fn tab_key(hints: &[MenuHint], at: usize, frame: &MenuFrame) -> (Prompt, (f32, f32), bool) {
    let hint = hints.iter().filter(|hint| matches!(hint.place, HintPlace::TabKey { .. })).nth(at);
    let prompt = hint.and_then(|hint| hint.keys.first().cloned()).unwrap_or(Prompt::Key(String::new()));
    let size = super::footer::key_size(&prompt, frame);
    (prompt, size, hint.is_some_and(|hint| hint.place == HintPlace::TabKey { live: true }))
}

/// Lays out the tabs among `hints`. None on a page without any.
pub fn row(hints: &[MenuHint], frame: &MenuFrame) -> Option<TabRow> {
    let names: Vec<_> = hints.iter().filter(|hint| matches!(hint.place, HintPlace::Tab { .. })).collect();
    let open = names.iter().position(|hint| hint.place == HintPlace::Tab { open: true })?;
    let (s, sizing) = (frame.scale(), frame.sizing());
    let (y, height) = (frame.tabs_y(), sizing.units(HEIGHT));
    let (gap, key, key_gap) = (GAP * s, KEY * s, KEY_GAP * s);
    // The key after the last tab goes on outwards when its cap is wider than a glyph.
    let last_key = tab_key(hints, 1, frame).1.0.max(key);
    let room = frame.tabs_right() - frame.text_left() - key - last_key - 2.0 * key_gap;
    let wide = |hint: &&MenuHint| (tab_label(&hint.label).width(sizing) + 2.0 * PAD * s).min(room);
    let widths: Vec<f32> = names.iter().map(wide).collect();
    let range = window(&widths, open, gap, room);
    let mut x = frame.text_left() + key + key_gap;
    let mut tabs = Vec::with_capacity(range.len());
    for index in range {
        tabs.push(Tab { index, rect: Rect::new(x + widths[index] / 2.0, y, widths[index], height) });
        x += widths[index] + gap;
    }
    // A row that is longer than the page keeps its last key in place while the tabs change under it.
    let end = match tabs.len() < names.len() {
        true => frame.tabs_right() - last_key,
        false => x - gap + key_gap,
    };
    let spot = |at: usize, left: f32| {
        let (prompt, size, live) = tab_key(hints, at, frame);
        // The first key ends where its room does and the last begins there, whatever their widths.
        let middle = match at {
            0 => left + key - size.0 / 2.0,
            _ => left + size.0 / 2.0,
        };
        (KeySpot { rect: Rect::new(middle, y, size.0, size.1), prompt }, live)
    };
    let keys = [spot(0, frame.text_left()), spot(1, end)];
    Some(TabRow { keys, tabs, open, count: names.len() })
}

/// The tab under a point, as [`FIRST_TAB`] and on.
pub fn tab_at(point: Vec2, hints: &[MenuHint], frame: &MenuFrame) -> Option<usize> {
    let over = |tab: &Tab| (point - Vec2::new(tab.rect.x, tab.rect.y)).abs();
    let on = |tab: &&Tab| over(tab).x <= tab.rect.w / 2.0 && over(tab).y <= 0.8 * tab.rect.h;
    row(hints, frame)?.tabs.iter().find(on).map(|tab| FIRST_TAB + tab.index)
}

/// What a click on a key at the ends of the tabs presses.
pub fn key_at(point: Vec2, hints: &[MenuHint], frame: &MenuFrame) -> Option<Action> {
    let row = row(hints, frame)?;
    let reach = KEY_GAP * frame.scale();
    let on = |(key, live): &(KeySpot, bool)| {
        let away = (point - Vec2::new(key.rect.x, key.rect.y)).abs();
        *live && away.x <= key.rect.w / 2.0 + reach && away.y <= key.rect.h / 2.0 + reach
    };
    let at = row.keys.iter().position(on)?;
    hints.iter().filter(|hint| matches!(hint.place, HintPlace::TabKey { .. })).nth(at)?.action
}

/// Which way the player went from tab `left` to the open one: 1 to a later one, -1 to an earlier one, and past an end on
/// in the same direction.
fn way(left: Option<usize>, open: usize, count: usize) -> f32 {
    let Some(left) = left.filter(|left| *left != open) else { return 0.0 };
    let round = count > 2 && open.abs_diff(left) == count - 1;
    match (open > left) != round {
        true => 1.0,
        false => -1.0,
    }
}

/// The row of tabs among `hints` for a page that is no menu, with the clocks of `slot` in `glides`.
pub fn tab_parts(
    hints: &[MenuHint],
    frame: MenuFrame,
    glides: &GlideCell,
    slot: SlotId,
    cx: &LayoutCx<'_>,
) -> Vec<Box<dyn Component>> {
    let mut parts = Parts::new(cx, frame, Pace::REST);
    parts.words = Some((glides.clone(), slot));
    parts.tabs(hints);
    parts.finish()
}

impl Parts<'_, '_> {
    /// The row of tabs among `hints`; nothing for a page without any.
    pub(super) fn tabs(&mut self, hints: &[MenuHint]) {
        let frame = self.frame();
        let Some(row) = row(hints, &frame) else { return };
        let (s, sizing) = (frame.scale(), frame.sizing());
        let come = ease_out(self.pace().open - 0.03, 0.17);
        let names: Vec<&str> = hints
            .iter()
            .filter(|hint| matches!(hint.place, HintPlace::Tab { .. }))
            .map(|hint| hint.label.as_str())
            .collect();
        let (first, last) = (row.tabs[0].rect, row.tabs[row.tabs.len() - 1].rect);
        let whole = Rect::new((first.min_x() + last.max_x()) / 2.0, first.y, last.max_x() - first.min_x(), first.h);
        let open = row.tabs.iter().find(|tab| tab.index == row.open).map_or(first, |tab| tab.rect);
        let (chip, pace) = self.chip_at(open, &names.concat(), row.open);
        let (ink, accent) = (self.colour(keys::INK, GROUND * come), self.colour(keys::ACCENT, come));
        self.shape(Shape::new().slab(whole, ink).shaded(chip, [accent, deep(accent)]));
        for tab in &row.tabs {
            let label = tab_label(names[tab.index]).fitted(tab.rect.w - PAD * s, sizing);
            // The words go dark as the chip slides under them.
            let under = (tab.rect.x - chip.x).abs() < (tab.rect.w + chip.w) / 4.0;
            let (key, alpha) = match under {
                true => (keys::ON_ACCENT, 1.0),
                false => (keys::TEXT, IDLE),
            };
            self.text(label.colour(key).opacity(alpha * come), (tab.rect.x, tab.rect.y), Align::Centre);
        }
        let went = way(pace.left, row.open, row.count);
        let push = (1.0 - ease_out(pace.moved, PUSH_SECS)) * went;
        for ((key, live), side) in row.keys.into_iter().zip([-1.0, 1.0]) {
            let pressed = (push * side).max(0.0);
            let rect = Rect { x: key.rect.x + side * PUSH * pressed * s, ..key.rect };
            let alpha = match live {
                true => 1.0,
                false => DEAD,
            };
            if pressed > 0.02 {
                let light = self.colour(keys::ACCENT, 0.55 * pressed);
                self.shape(Shape::new().light((rect.x, rect.y), (0.9 * rect.w, 1.1 * rect.h), light));
            }
            self.key(&KeySpot { rect, ..key }, alpha * come);
        }
    }

    /// Where the chip is on its way to `open`, the tab `at` of those called `names`, and the clock of the tabs.
    fn chip_at(&self, open: Rect, names: &str, at: usize) -> (Rect, Pace) {
        let Some((glides, slot)) = &self.words else { return (open, Pace::REST) };
        let time = self.cx().time_s;
        let track = |i: u32| SlotId::new(slot.raw() + TRACKS + i * 0x1000);
        let go = |i: u32, to: f32| glides.follow(track(i), names, to, time, glide::GLIDE_SECS);
        let pace = glides.pace.of(track(2), (names, at), time, false);
        (Rect { x: go(0, open.x), w: go(1, open.w), ..open }, pace)
    }
}

#[cfg(test)]
#[path = "tabs_tests.rs"]
mod tests;

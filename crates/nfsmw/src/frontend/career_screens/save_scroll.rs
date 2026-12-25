//! Profile list navigation. The eight text objects are a window into the sorted alias list.

use super::{AliasListLogic, Cx, ROWS, moved};
use blackbox_feng::{ObjectRef, fe_hash_upper};
use glam::Vec2;

const TRACK: &str = "scrollbar_Backing";
const THUMB: &str = "scrollbar_Handle";
const UP: &str = "scrollbar_Arrow_1";
const DOWN: &str = "scrollbar_Arrow_2";

impl AliasListLogic {
    /// Keyboard and pad selection only move the window at its edges.
    pub(super) fn step(&mut self, down: bool) -> bool {
        let next = moved(self.selected, self.aliases.len(), down);
        if next == self.selected {
            return false;
        }
        self.selected = next;
        self.first = self.first.clamp(next.saturating_sub(ROWS - 1), next);
        true
    }

    /// Wheel input moves the list immediately, keeping the selected name in its slot
    /// until the window runs out of travel. Further notches reach the first or last name.
    pub(super) fn scroll_by(&mut self, cx: &mut Cx, delta: isize) {
        let last = self.aliases.len().saturating_sub(1);
        let next = self.selected.saturating_add_signed(delta).min(last);
        if next == self.selected {
            return;
        }
        self.selected = next;
        self.first = self.first.saturating_add_signed(delta).min(self.aliases.len().saturating_sub(ROWS));
        self.show(cx);
    }

    pub(super) fn show_scrollbar(&self, cx: &mut Cx) {
        let overflow = self.aliases.len().saturating_sub(ROWS);
        for name in [TRACK, THUMB, UP, DOWN] {
            if let Some(object) = cx.named(name) {
                cx.rt.set_hidden(object, overflow == 0);
            }
        }
        if overflow == 0 {
            return;
        }
        for (name, end) in [(UP, self.first == 0), (DOWN, self.first == overflow)] {
            let Some(arrow) = cx.named(name) else { continue };
            let script = fe_hash_upper(if end { "DIM" } else { "NORMAL" });
            if cx.rt.script_of(arrow) != Some(script) {
                cx.rt.run_script(arrow, script);
            }
        }
        let (Some(track), Some(thumb)) = (cx.named(TRACK), cx.named(THUMB)) else { return };
        let (Some(pos), Some(size), Some(handle)) = (cx.rt.position(track), cx.rt.size(track), cx.rt.size(thumb))
        else {
            return;
        };
        let height = size.y.abs();
        let length = (height * ROWS as f32 / self.aliases.len() as f32).max(handle.x.abs()).min(height);
        let fraction = self.first as f32 / overflow as f32;
        cx.rt.set_size_xy(thumb, handle.x, length);
        cx.rt.set_position_xy(thumb, pos.x, pos.y + (fraction - 0.5) * (height - length));
    }

    pub(super) fn click_scrollbar(&mut self, cx: &mut Cx, point: Vec2) -> bool {
        if self.aliases.len() <= ROWS {
            return false;
        }
        // The arrow groups themselves have unit size. Hit their visible images as well.
        let tree = cx.rt.tree(cx.package);
        for (name, delta) in [(UP, -1), (DOWN, 1)] {
            let Some(arrow) = cx.named(name) else { continue };
            let objects: Vec<_> = tree
                .nodes
                .iter()
                .filter(|node| node.index == arrow.index || node.parent == Some(arrow.index))
                .map(|node| ObjectRef { package: cx.package, index: node.index })
                .collect();
            if cx.rt.object_at(&objects, point).is_some() {
                self.shift_window(cx, delta);
                return true;
            }
        }
        let (Some(track), Some(thumb)) = (cx.named(TRACK), cx.named(THUMB)) else { return false };
        if cx.rt.object_at(&[track, thumb], point).is_none() {
            return false;
        }
        if let Some(quad) = cx.rt.object_quad(thumb) {
            let y = quad.inverse().transform_point3(point.extend(0.0)).y;
            if y.abs() > 0.5 {
                self.shift_window(cx, y.signum() as isize * ROWS as isize);
            }
        }
        true
    }

    /// Hit testing and drawing share the same first visible alias.
    pub(super) fn row_at(&self, cx: &Cx, point: glam::Vec2) -> Option<usize> {
        use crate::frontend::logic::anchor_offset;
        let start = self.first;
        let tree = cx.rt.tree(cx.package);
        let mut best = None;
        for slot in 0..ROWS.min(self.aliases.len().saturating_sub(start)) {
            let Some(object) = cx.named(&format!("option_name_{}", slot + 1)) else { continue };
            let Some(node) = tree.nodes.iter().find(|node| node.index == object.index && node.visible) else {
                continue;
            };
            let Some(info) = cx.rt.string_info(object) else { continue };
            // String quads carry scale, not their drawn text dimensions. Hit the authored
            // column and measured line height rather than the one-unit transform box.
            let scale = glam::Vec2::new(info.scale.0.abs().max(1e-6), info.scale.1.abs().max(1e-6));
            let measured = cx.text_size(object).abs() / scale;
            let width = measured.x.max(info.max_width.max(0) as f32);
            let height = measured.y.max(1.0);
            let origin = glam::Vec2::new(
                anchor_offset(info.justification, width, 1, 2),
                anchor_offset(info.justification, height, 4, 8),
            );
            let local = node.world.inverse().transform_point3(point.extend(0.0)).truncate();
            if !local.is_finite()
                || (local - origin).cmplt(glam::Vec2::splat(-4.0)).any()
                || (local - origin).cmpgt(glam::Vec2::new(width, height) + glam::Vec2::splat(4.0)).any()
            {
                continue;
            }
            let distance = (local.y - origin.y - height * 0.5).abs();
            if best.is_none_or(|(_, previous)| distance < previous) {
                best = Some((start + slot, distance));
            }
        }
        best.map(|(index, _)| index)
    }

    fn shift_window(&mut self, cx: &mut Cx, delta: isize) {
        let last = self.aliases.len().saturating_sub(ROWS);
        let first = self.first.saturating_add_signed(delta).min(last);
        self.scroll_by(cx, first as isize - self.first as isize);
    }
}

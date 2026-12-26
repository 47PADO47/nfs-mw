//! Stick travel is independent of window size, frame rate, camera inversion and driving sensitivity.

use glam::Vec2;

use super::{MapInput, PlacedBlip, WorldMap};

pub(super) fn travel(stick: [f32; 2], seconds: f32) -> [f32; 2] {
    let v = Vec2::from(stick);
    let strength = ((v.length() - 0.18) / 0.82).clamp(0.0, 1.0);
    (v.normalize_or_zero() * strength * strength * seconds.clamp(0.0, 0.1) * 0.85).to_array()
}

impl WorldMap {
    pub(super) fn move_stick(&mut self, delta: [f32; 2], input: &MapInput) {
        let view = self.cursor.unwrap_or([0.5; 2]).map(|v| v.clamp(0.0, 1.0));
        if input.zoom_all {
            self.camera = self.camera.go_home();
            self.cursor = Some([0.5; 2]);
            return;
        }
        if input.zoom_lines != 0.0 {
            let at = self.camera.to_picture(view);
            self.camera.step(input.zoom_lines);
            self.cursor = Some(self.camera.anchor(at, view));
            return;
        }
        self.cursor = Some(view);
        if delta == [0.0; 2] {
            return;
        }
        // Keep the unsnapped point separate from the drawn brackets. Otherwise
        // small pushes start over at the icon every frame and cannot escape it.
        let next = std::array::from_fn(|i| view[i] + delta[i]);
        let at = self.camera.to_picture(next).map(|v| v.clamp(0.0, 1.0));
        self.cursor = Some(self.camera.anchor(at, next.map(|v| v.clamp(0.12, 0.88))));
    }

    pub(super) fn jump(&mut self, direction: i8, blips: &[PlacedBlip]) {
        let indices = self.listed(blips);
        let count = indices.len();
        if count == 0 {
            return;
        }
        let current = indices.iter().position(|&i| Some(i) == self.attached);
        let row = match direction > 0 {
            true => current.map_or(0, |row| (row + 1) % count),
            false => current.map_or(count - 1, |row| (row + count - 1) % count),
        };
        let index = indices[row];
        self.cursor = Some(self.camera.anchor(blips[index].map, [0.5; 2]));
        self.attached = Some(index);
        self.hold_focus = true;
        self.list_scroll = row.saturating_sub(super::legend::VISIBLE_ROWS - 1);
    }
}

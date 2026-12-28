//! A row that holds a colour. Pressing it opens three sliders under it, so a controller can mix one too.
use egui::ecolor::Hsva;
use egui::{Id, Stroke, StrokeKind, Ui, pos2, vec2};

use super::row::{self, Row, Spec};
use super::{Fmt, slider, with};

/// A row with a colour. `default`: the colour the row can go back to; `None` for one that has none.
pub(crate) fn colour(
    ui: &mut Ui,
    label: &str,
    value: &mut [u8; 3],
    default: impl Into<Option<[u8; 3]>>,
    help: &str,
) -> bool {
    let default = default.into();
    let changed = default.is_some_and(|default| default != *value);
    let Some((row, open)) = begin(ui, label, *value, changed, "", help) else { return false };
    let before = *value;
    if row.reset {
        *value = default.unwrap_or(*value);
        forget(ui, &row);
    }
    if open {
        mix(ui, &row, value);
    }
    *value != before
}

/// A colour that is `None` until one is mixed: `shown` is what is there meanwhile, `none` the word for it.
pub(crate) fn colour_or(
    ui: &mut Ui,
    label: &str,
    value: &mut Option<[u8; 3]>,
    (shown, none): ([u8; 3], &str),
    help: &str,
) -> bool {
    let word = match value {
        Some(_) => "",
        None => none,
    };
    let Some((row, open)) = begin(ui, label, value.unwrap_or(shown), value.is_some(), word, help) else {
        return false;
    };
    let before = *value;
    if row.reset {
        *value = None;
        forget(ui, &row);
    }
    if open {
        let mut mixed = value.unwrap_or(shown);
        if mix(ui, &row, &mut mixed) {
            *value = Some(mixed);
        }
    }
    *value != before
}

/// The row with its swatch, and whether its sliders are open.
fn begin(ui: &mut Ui, label: &str, shown: [u8; 3], changed: bool, word: &str, help: &str) -> Option<(Row, bool)> {
    let row = row::begin(ui, &Spec { label, help, changed, focusable: true })?;
    let key = row.id.with("open");
    let mut open = ui.data(|data| data.get_temp(key)).unwrap_or(false);
    if row.response.clicked() {
        open = !open;
        ui.data_mut(|data| data.insert_temp(key, open));
        forget(ui, &row);
    }
    let size = vec2(64.0, row.control.height());
    let swatch = egui::Rect::from_min_size(pos2(row.control.right() - size.x, row.control.top()), size);
    let radius = ui.visuals().widgets.inactive.corner_radius;
    let [r, g, b] = shown;
    let line = match open || row.focused {
        true => row.look.accent,
        false => row.look.line,
    };
    let fill = egui::Color32::from_rgb(r, g, b);
    ui.painter().rect(swatch, radius, fill, Stroke::new(1.0, line), StrokeKind::Inside);
    let at = swatch.left_center() - vec2(8.0, 0.0);
    ui.painter().text(at, egui::Align2::RIGHT_CENTER, word, super::look::small(ui), row.look.muted);
    Some((row, open))
}

fn mixed_id(row: &Row) -> Id {
    row.id.with("mixed")
}

fn forget(ui: &Ui, row: &Row) {
    ui.data_mut(|data| data.remove::<[f32; 3]>(mixed_id(row)));
}

/// The three sliders. What they stand at is kept while they are open, since grey has no hue to read back.
fn mix(ui: &mut Ui, row: &Row, value: &mut [u8; 3]) -> bool {
    let kept: Option<[f32; 3]> = ui.data(|data| data.get_temp(mixed_id(row)));
    let current = kept.filter(|kept| rgb(*kept) == *value).unwrap_or_else(|| {
        let hsv = Hsva::from_srgb(*value);
        [hsv.h * 360.0, hsv.s * 100.0, hsv.v * 100.0]
    });
    let [mut hue, mut strength, mut light] = current;
    let (scope, within) =
        with(ui.ctx(), |state| (state.scope.replace(row.id), std::mem::replace(&mut state.within, true)));
    let changed = ui
        .indent(row.id.with("sliders"), |ui| {
            let hue = slider(ui, "Hue", &mut hue, 0.0..=360.0, None, Fmt::unit("°"), "");
            let strength = slider(ui, "Strength", &mut strength, 0.0..=100.0, None, Fmt::PERCENT, "");
            let light = slider(ui, "Brightness", &mut light, 0.0..=100.0, None, Fmt::PERCENT, "");
            hue || strength || light
        })
        .inner;
    with(ui.ctx(), |state| (state.scope, state.within) = (scope, within));
    if changed {
        *value = rgb([hue, strength, light]);
    }
    ui.data_mut(|data| data.insert_temp(mixed_id(row), [hue, strength, light]));
    changed
}

fn rgb([hue, strength, light]: [f32; 3]) -> [u8; 3] {
    Hsva::new(hue / 360.0, strength / 100.0, light / 100.0, 1.0).to_srgb()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sliders_name_the_colours_they_mix() {
        assert_eq!(rgb([0.0, 100.0, 100.0]), [255, 0, 0]);
        assert_eq!(rgb([240.0, 100.0, 100.0]), [0, 0, 255]);
        assert_eq!(rgb([90.0, 0.0, 100.0]), [255, 255, 255], "a hue is kept through white");
    }
}

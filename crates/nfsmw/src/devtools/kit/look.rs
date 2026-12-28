//! The colours the kit paints with, from the style the active theme gave (`theme_style`).
use egui::{Color32, FontId, TextStyle, Ui, Visuals};

/// The words, lines and fills of the panels.
#[derive(Clone, Copy)]
pub(crate) struct Look {
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    /// What is on, chosen or in focus.
    pub accent: Color32,
    /// Text on a fill of the accent.
    pub on_accent: Color32,
    /// The fill of a control, and of one under the pointer.
    pub control: Color32,
    pub hover: Color32,
    pub line: Color32,
}

/// A field for one line of text. Up and down leave it for the row above or below, which is all a controller can do there.
pub(super) fn field(text: &mut String) -> egui::TextEdit<'_> {
    let keys = egui::EventFilter { horizontal_arrows: true, ..Default::default() };
    egui::TextEdit::singleline(text).event_filter(keys)
}

/// A cross, `size` points wide: egui's fonts have no sign for it.
pub(super) fn cross(ui: &Ui, center: egui::Pos2, size: f32, ink: Color32) {
    let (half, stroke) = (size / 2.0, egui::Stroke::new(1.5, ink));
    for tilt in [egui::vec2(half, half), egui::vec2(half, -half)] {
        ui.painter().line_segment([center - tilt, center + tilt], stroke);
    }
}

impl Look {
    pub(crate) const GOOD: Color32 = Color32::from_rgb(104, 211, 145);
    pub(crate) const WARN: Color32 = Color32::from_rgb(255, 196, 92);
    pub(crate) const BAD: Color32 = Color32::from_rgb(255, 107, 97);

    pub(crate) fn of(visuals: &Visuals) -> Self {
        let text = visuals.override_text_color.unwrap_or(visuals.widgets.noninteractive.fg_stroke.color);
        let accent = visuals.hyperlink_color;
        Self {
            text,
            muted: text.gamma_multiply(0.66),
            faint: text.gamma_multiply(0.42),
            accent,
            on_accent: ink_on(accent),
            control: Color32::from_white_alpha(16),
            hover: Color32::from_white_alpha(30),
            line: Color32::from_white_alpha(20),
        }
    }
}

/// Black or white, whichever reads better on `fill`.
fn ink_on(fill: Color32) -> Color32 {
    let light = 0.299 * f32::from(fill.r()) + 0.587 * f32::from(fill.g()) + 0.114 * f32::from(fill.b());
    match light > 140.0 {
        true => Color32::from_rgb(16, 17, 20),
        false => Color32::WHITE,
    }
}

pub(super) fn body(ui: &Ui) -> FontId {
    TextStyle::Body.resolve(ui.style())
}

pub(super) fn small(ui: &Ui) -> FontId {
    TextStyle::Small.resolve(ui.style())
}

/// The height of a row: it follows the theme's text size.
pub(super) fn row_height(ui: &Ui) -> f32 {
    (body(ui).size * 1.9).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_on_the_accent_stays_readable() {
        assert_eq!(ink_on(Color32::from_rgb(255, 200, 80)), Color32::from_rgb(16, 17, 20));
        assert_eq!(ink_on(Color32::from_rgb(20, 60, 160)), Color32::WHITE);
    }
}

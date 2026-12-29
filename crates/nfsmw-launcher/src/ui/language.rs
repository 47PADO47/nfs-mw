//! The launcher's language, in the top edge of the window beside its buttons: a globe and one slanted bar, whose lit part
//! slides to the language in use.

use eframe::egui::{CursorIcon, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2};

use super::theme::{self, EMBER, INK, QUIET, SIGNAL, TEXT};
use super::widgets;
use crate::app::App;
use crate::i18n::{self, Language};

const CELL: f32 = 42.0;
const HEIGHT: f32 = 24.0;
/// The two window buttons, and the air beside them.
const BUTTONS: f32 = 92.0 + 18.0;

impl App {
    pub fn language_switch(&mut self, ui: &mut Ui, whole: Rect) {
        // What runs or waits for an answer keeps the language it started in.
        let free = self.dialog.is_none()
            && self.report.is_none()
            && !self.graphics_files.open()
            && self.xbox.installing.is_none()
            && !self.browser.installing()
            && !self.upgrade.busy();
        let current = i18n::current();
        let pressed = ui.add_enabled_ui(free, |ui| bar(ui, whole, current)).inner;
        let Some(language) = pressed.filter(|&language| language != current) else { return };
        self.own.language = Some(language);
        i18n::set(language);
        Self::title(ui.ctx());
        self.message = None;
        self.browser.forget_skipped();
        self.graphics_files.clear_message();
        self.save_own(ui.ctx());
    }
}

/// Draw the bar. Gives the language that was pressed.
fn bar(ui: &mut Ui, whole: Rect, current: Language) -> Option<Language> {
    let size = vec2(CELL * Language::ALL.len() as f32, HEIGHT);
    let track = Rect::from_min_size(pos2(whole.right() - BUTTONS - size.x, whole.top() + 7.0), size);
    let cell = |at: f32| Rect::from_min_size(track.min + vec2(CELL * at, 0.0), vec2(CELL, HEIGHT));
    globe(ui.painter(), pos2(track.left() - 14.0, track.center().y));
    widgets::bar(ui.painter(), track, theme::raised());
    widgets::bar_outline(ui.painter(), track, Stroke::new(1.0, theme::rule()));

    let chosen = Language::ALL.iter().position(|&language| language == current).unwrap_or(0);
    let lit = ui.ctx().animate_value_with_time(Id::new("language slide"), chosen as f32, 0.16);
    widgets::bar_blend(ui.painter(), cell(lit).shrink(2.0), SIGNAL, EMBER);

    let mut pressed = None;
    for (at, language) in Language::ALL.into_iter().enumerate() {
        let (rect, on) = (cell(at as f32), at == chosen);
        let response = ui.interact(rect, Id::new(("language", language.tag())), Sense::click());
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, enabled, on, language.name()));
        if response.has_focus() {
            widgets::bar_outline(ui.painter(), rect.expand(1.5), Stroke::new(1.5, TEXT));
        }
        let colour = match on {
            true => INK,
            false if response.hovered() => TEXT,
            false => QUIET,
        };
        let name = widgets::slanted(ui, language.tag(), theme::display(16.0), colour);
        ui.painter().galley(rect.center() - name.size() / 2.0, name, colour);
        if response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(language.name()).clicked() {
            pressed = Some(language);
        }
    }
    pressed
}

fn globe(painter: &Painter, centre: Pos2) {
    const RADIUS: f32 = 7.0;
    let stroke = Stroke::new(1.2, QUIET);
    painter.circle_stroke(centre, RADIUS, stroke);
    painter.add(Shape::ellipse_stroke(centre, vec2(RADIUS * 0.45, RADIUS), stroke));
    painter.line_segment([centre - vec2(RADIUS, 0.0), centre + vec2(RADIUS, 0.0)], stroke);
}

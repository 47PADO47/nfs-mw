//! The window's own edge: the title, the buttons, and moving and sizing it.

use crate::i18n::t;
use eframe::egui::viewport::ResizeDirection;
use eframe::egui::{Align2, CursorIcon, Id, Rect, Sense, Stroke, Ui, ViewportCommand, pos2, vec2};

use super::theme::{self, QUIET, SIGNAL, TEXT};

const EDGE: f32 = 6.0;

pub fn show(ui: &mut Ui, whole: Rect) {
    let top = Rect::from_min_size(whole.min, vec2(whole.width(), 40.0));
    let ctx = ui.ctx().clone();
    let drag = ui.interact(top, Id::new("window drag"), Sense::drag());
    if drag.drag_started() {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    for (at, cross) in [(0, true), (1, false)] {
        let rect = Rect::from_min_size(pos2(whole.right() - 46.0 * (at + 1) as f32, whole.top()), vec2(46.0, 32.0));
        let response = ui.interact(rect, Id::new(("window button", at)), Sense::CLICK);
        if response.hovered() {
            ui.painter().rect_filled(rect, 0.0, if cross { theme::DANGER } else { theme::raised() });
        }
        let (centre, stroke) = (rect.center(), Stroke::new(1.4, if response.hovered() { TEXT } else { QUIET }));
        let command = match cross {
            true => {
                ui.painter().line_segment([centre + vec2(-5.0, -5.0), centre + vec2(5.0, 5.0)], stroke);
                ui.painter().line_segment([centre + vec2(5.0, -5.0), centre + vec2(-5.0, 5.0)], stroke);
                ViewportCommand::Close
            }
            false => {
                ui.painter().line_segment([centre + vec2(-6.0, 3.0), centre + vec2(6.0, 3.0)], stroke);
                ViewportCommand::Minimized(true)
            }
        };
        if response.clicked() {
            ctx.send_viewport_cmd(command);
        }
    }
    edges(ui, whole);
}

/// Pulling the right side, the bottom and their corner sizes the window.
fn edges(ui: &mut Ui, whole: Rect) {
    let corner = Rect::from_min_max(whole.max - vec2(14.0, 14.0), whole.max);
    let right = Rect::from_min_max(pos2(whole.right() - EDGE, whole.top() + 40.0), pos2(whole.right(), corner.top()));
    let bottom = Rect::from_min_max(pos2(whole.left(), whole.bottom() - EDGE), pos2(corner.left(), whole.bottom()));
    for (rect, direction, cursor) in [
        (right, ResizeDirection::East, CursorIcon::ResizeHorizontal),
        (bottom, ResizeDirection::South, CursorIcon::ResizeVertical),
        (corner, ResizeDirection::SouthEast, CursorIcon::ResizeNwSe),
    ] {
        let response =
            ui.interact(rect, Id::new(("window edge", format!("{direction:?}"))), Sense::DRAG).on_hover_cursor(cursor);
        if response.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
}

/// The name of the program, above the menu.
pub fn name(ui: &mut Ui) {
    let first = super::widgets::slanted(ui, "Most", theme::display(54.0), TEXT);
    let second = super::widgets::slanted(ui, "Wanted", theme::display(54.0), SIGNAL);
    let line = first.size().y * 0.80;
    let (rect, _) = ui.allocate_exact_size(vec2(260.0, line * 2.0 + 34.0), Sense::hover());
    ui.painter().galley(rect.min, first, TEXT);
    ui.painter().galley(rect.min + vec2(0.0, line), second, SIGNAL);
    ui.painter().text(
        rect.min + vec2(4.0, line * 2.0 + 14.0),
        Align2::LEFT_TOP,
        t!("brand-subtitle"),
        theme::strong(12.0),
        QUIET,
    );
}

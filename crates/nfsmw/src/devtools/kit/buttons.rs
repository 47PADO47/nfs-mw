//! Rows that do something: one action, or a few side by side.
use egui::{FontId, Key, Rect, Sense, Ui, pos2, vec2};

use super::controls::keep_sideways;
use super::look;
use super::pick::{neighbour, segment_fill};
use super::row::{self, Row, Spec};

/// A row that does one thing: the whole row is the button, `verb` says what a press does.
pub(crate) fn action(ui: &mut Ui, label: &str, verb: &str, help: &str) -> bool {
    let Some(row) = row::begin(ui, &Spec { label, help, changed: false, focusable: true }) else { return false };
    let font = FontId::proportional(look::body(ui).size * 0.93);
    let width = ui.painter().layout_no_wrap(verb.to_owned(), font.clone(), row.look.text).size().x + 22.0;
    let button = Rect::from_min_max(pos2(row.control.right() - width, row.control.top()), row.control.max);
    let ink = face(ui, &row, button, row.response.hovered(), row.focused);
    ui.painter().text(button.center(), egui::Align2::CENTER_CENTER, verb, font, ink);
    row.response.clicked()
}

/// A row that opens something else: a page, a panel.
pub(crate) fn link(ui: &mut Ui, label: &str, detail: &str, help: &str) -> bool {
    let Some(row) = row::begin(ui, &Spec { label, help, changed: false, focusable: true }) else { return false };
    let font = look::body(ui);
    let end = row.control.right_center();
    ui.painter().text(end, egui::Align2::RIGHT_CENTER, "›", FontId::proportional(font.size * 1.3), row.look.muted);
    ui.painter().text(end - vec2(18.0, 0.0), egui::Align2::RIGHT_CENTER, detail, font, row.look.muted);
    row.response.clicked()
}

/// A few actions on one row. Left and right move between them, Enter presses. Returns the one pressed.
pub(crate) fn buttons(ui: &mut Ui, label: &str, names: &[&str], help: &str) -> Option<usize> {
    let row = row::begin(ui, &Spec { label, help, changed: false, focusable: true })?;
    let key = row.id.with("mark");
    let mut mark: usize = ui.data(|data| data.get_temp(key)).unwrap_or(0).min(names.len().saturating_sub(1));
    let mut pressed = None;
    if row.focused {
        keep_sideways(ui, &row);
        let (left, right, enter) =
            ui.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight), i.key_pressed(Key::Enter)));
        if left != right {
            mark = neighbour(Some(mark), names.len(), right).unwrap_or(0);
        }
        ui.data_mut(|data| data.insert_temp(key, mark));
        pressed = enter.then_some(mark);
    }
    const GAP: f32 = 4.0;
    let width = (row.control.width() + GAP) / names.len().max(1) as f32 - GAP;
    let font = FontId::proportional(look::body(ui).size * 0.93);
    for (at, name) in names.iter().enumerate() {
        let left = row.control.left() + at as f32 * (width + GAP);
        let rect = Rect::from_min_size(pos2(left, row.control.top()), vec2(width, row.control.height()));
        let button = ui.interact(rect, row.id.with(("button", at)), Sense::CLICK);
        if button.clicked() {
            pressed = Some(at);
        }
        let ink = face(ui, &row, rect, button.hovered(), row.focused && at == mark);
        let name = row::elided(ui, name, font.clone(), ink, width - 6.0);
        ui.painter().galley(rect.center() - name.size() / 2.0, name, ink);
    }
    pressed
}

/// A button's fill; the colour of its words is returned.
fn face(ui: &Ui, row: &Row, rect: Rect, hovered: bool, marked: bool) -> egui::Color32 {
    let radius = ui.visuals().widgets.inactive.corner_radius;
    ui.painter().rect_filled(rect, radius, row.look.control);
    segment_fill(ui, row, rect, radius, marked, hovered);
    match marked {
        true => row.look.on_accent,
        false => row.look.text,
    }
}

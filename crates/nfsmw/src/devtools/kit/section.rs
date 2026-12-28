//! What stands between rows: headings, groups that fold away, notes and conditions.
use egui::{Key, RichText, Sense, Stroke, Ui, pos2, vec2};

use super::{look, look::Look, row, with};

/// A heading over the rows that follow. While something is searched it waits for a row that matches.
pub(crate) fn heading(ui: &mut Ui, text: &str) {
    if super::searching(ui.ctx()) {
        with(ui.ctx(), |state| state.heading = Some(text.to_owned()));
        return;
    }
    draw_heading(ui, text);
}

pub(super) fn draw_heading(ui: &mut Ui, text: &str) {
    let look = Look::of(ui.visuals());
    let first = ui.min_rect().height() < 1.0;
    if !first {
        ui.add_space(look::row_height(ui) * 0.35);
    }
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), look::row_height(ui) * 0.9));
    let galley = ui.painter().layout_no_wrap(text.to_owned(), look::small(ui), look.accent);
    let at = pos2(rect.left() + 10.0, rect.bottom() - galley.size().y - 5.0);
    let line = at.x + galley.size().x + 10.0;
    ui.painter().hline(line..=rect.right() - 10.0, at.y + galley.size().y / 2.0, Stroke::new(1.0, look.line));
    ui.painter().galley(at, galley, look.accent);
}

/// Rows that fold away under one line. Closed until opened; open while something is searched.
pub(crate) fn group(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    let ctx = ui.ctx().clone();
    if super::searching(&ctx) {
        with(&ctx, |state| state.heading = Some(title.to_owned()));
        add(ui);
        return;
    }
    let id = with(&ctx, |state| state.id_of("group", title));
    let mut open = ctx.data(|data| data.get_temp(id)).unwrap_or(false);
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), look::row_height(ui)));
    let response = ui.interact(rect, id, Sense::click());
    // The first pass of a panel only measures it, and nothing in it can take the focus yet.
    if ui.is_enabled() && with(&ctx, |state| std::mem::take(&mut state.focus_first)) {
        response.request_focus();
    }
    let look = Look::of(ui.visuals());
    let radius = ui.visuals().widgets.inactive.corner_radius;
    let fill = match (response.has_focus(), response.hovered()) {
        (true, _) => look.accent.gamma_multiply(0.16),
        (false, true) => look.hover,
        (false, false) => look.control.gamma_multiply(0.6),
    };
    ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), radius, fill);
    let font = look::body(ui);
    let name = ui.painter().layout_no_wrap(title.to_owned(), font.clone(), look.text);
    ui.painter().galley(pos2(rect.left() + 10.0, rect.center().y - name.size().y / 2.0), name, look.text);
    let sign = match open {
        true => "−",
        false => "+",
    };
    ui.painter().text(rect.right_center() - vec2(16.0, 0.0), egui::Align2::CENTER_CENTER, sign, font, look.muted);
    if response.has_focus() {
        let filter = egui::EventFilter { horizontal_arrows: true, ..Default::default() };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(id, filter));
        let (left, right) = ui.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight)));
        open = (open || right) && !left;
    }
    if response.clicked() {
        open = !open;
    }
    ctx.data_mut(|data| data.insert_temp(id, open));
    if open {
        add(ui);
        ui.add_space(6.0);
    }
}

/// The rows of `add` can be used only when `ready`; else the footer says why not.
pub(crate) fn needs<R>(ui: &mut Ui, ready: bool, why: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    if ready || !ui.is_enabled() {
        return add(ui);
    }
    let before = with(ui.ctx(), |state| state.needs.replace(why.to_owned()));
    let out = ui.add_enabled_ui(false, add).inner;
    with(ui.ctx(), |state| state.needs = before);
    out
}

/// A line of text among the rows, for what no row can say.
pub(crate) fn note(ui: &mut Ui, text: &str) {
    let ink = Look::of(ui.visuals()).muted;
    line(ui, RichText::new(text).small().color(ink), text);
}

/// A note about something that is wrong or missing.
pub(crate) fn warn(ui: &mut Ui, text: &str) {
    line(ui, RichText::new(text).small().color(Look::WARN), text);
}

fn line(ui: &mut Ui, rich: RichText, plain: &str) {
    let (query, changed) = with(ui.ctx(), |state| (state.query.clone(), state.changed.is_some()));
    if changed {
        return;
    }
    if !query.is_empty() && !row::matches(&query, &[plain]) {
        return;
    }
    egui::Frame::NONE.inner_margin(egui::Margin::symmetric(10, 3)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(rich).wrap());
    });
}

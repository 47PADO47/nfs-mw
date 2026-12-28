//! A row with one value of a few: all of them side by side when they fit, else `‹ value ›` with a list behind it.
use egui::{CornerRadius, EventFilter, FontId, Id, Key, Popup, PopupCloseBehavior, Rect, Sense, Ui, pos2, vec2};

use super::controls::keep_sideways;
use super::look;
use super::row::{self, Row, Spec};

/// More choices than this never stand side by side.
const SEGMENTS: usize = 5;

/// A value the row names with its own `Display`.
pub(crate) fn pick<T: PartialEq + Copy + std::fmt::Display>(
    ui: &mut Ui,
    label: &str,
    value: &mut T,
    options: &[T],
    default: impl Into<Option<T>>,
    help: &str,
) -> bool {
    pick_named(ui, label, value, options, default, |value| words(&value.to_string()), help)
}

/// The names that are letters, not words.
const LETTERS: [&str; 11] = ["fsr1", "fsr3", "fsr4", "dlss", "smaa", "fxaa", "taa", "ssao", "aces", "dx12", "gl"];

/// A setting's name as a word: `very-high` reads "Very high", `smaa` "SMAA".
fn words(name: &str) -> String {
    if name == "xegtao" {
        return "XeGTAO".to_owned();
    }
    if LETTERS.contains(&name) {
        return name.to_uppercase();
    }
    let mut text = name.replace(['-', '_'], " ");
    if let Some(first) = text.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    text
}

/// A value named by `name`. A value that is none of `options` stays until another is chosen.
pub(crate) fn pick_named<T: PartialEq + Clone>(
    ui: &mut Ui,
    label: &str,
    value: &mut T,
    options: &[T],
    default: impl Into<Option<T>>,
    name: impl Fn(&T) -> String,
    help: &str,
) -> bool {
    let default = default.into();
    let changed = default.as_ref().is_some_and(|default| default != value);
    let Some(row) = row::begin(ui, &Spec { label, help, changed, focusable: true }) else { return false };
    let names: Vec<String> = options.iter().map(&name).collect();
    let current = options.iter().position(|option| option == value);
    let mut asked = match segments(ui, &row, &names, current) {
        Some(asked) => asked,
        None => stepper(ui, &row, &names, current, &name(value)),
    }
    .map(|at| options[at].clone());
    if row.reset {
        asked = default;
    }
    let Some(asked) = asked.filter(|asked| asked != value) else { return false };
    *value = asked;
    true
}

/// The neighbour of `current` in a list of `count`, round the ends.
pub(super) fn neighbour(current: Option<usize>, count: usize, forward: bool) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match (current, forward) {
        (None, true) => 0,
        (None, false) => last,
        (Some(at), true) => (at + 1) % count,
        (Some(at), false) => (at + last) % count,
    })
}

/// The arrows on the row in focus, as a move through `count` values.
fn arrows(ui: &Ui, row: &Row, current: Option<usize>, count: usize) -> Option<usize> {
    if !row.focused {
        return None;
    }
    keep_sideways(ui, row);
    let (left, right) = ui.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight)));
    match (left, right) {
        (true, false) => neighbour(current, count, false),
        (false, true) => neighbour(current, count, true),
        _ => None,
    }
}

/// Every choice side by side. The outer `None`: they do not fit.
fn segments(ui: &mut Ui, row: &Row, names: &[String], current: Option<usize>) -> Option<Option<usize>> {
    if names.len() > SEGMENTS || names.is_empty() || current.is_none() {
        return None;
    }
    let font = FontId::proportional(look::body(ui).size * 0.93);
    let widths: Vec<f32> = names
        .iter()
        .map(|name| ui.painter().layout_no_wrap(name.clone(), font.clone(), row.look.text).size().x + 18.0)
        .collect();
    let total: f32 = widths.iter().sum();
    if total > row.control.width() {
        return None;
    }
    let bar = Rect::from_min_max(pos2(row.control.right() - total, row.control.top()), row.control.max);
    let radius = ui.visuals().widgets.inactive.corner_radius;
    ui.painter().rect_filled(bar, radius, row.look.control);
    let mut asked = arrows(ui, row, current, names.len());
    if row.focused && ui.input(|i| i.key_pressed(Key::Enter)) {
        asked = neighbour(current, names.len(), true);
    }
    let mut left = bar.left();
    for (at, (name, width)) in names.iter().zip(widths).enumerate() {
        let rect = Rect::from_min_size(pos2(left, bar.top()), vec2(width, bar.height()));
        left += width;
        let part = ui.interact(rect, row.id.with(("part", at)), Sense::CLICK);
        if part.clicked() {
            asked = Some(at);
        }
        let ink = segment_fill(ui, row, rect, radius, current == Some(at), part.hovered());
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, name, font.clone(), ink);
    }
    Some(asked)
}

/// Paint one part of a bar of choices and say what colour its words are.
pub(super) fn segment_fill(
    ui: &Ui,
    row: &Row,
    rect: Rect,
    radius: CornerRadius,
    chosen: bool,
    hovered: bool,
) -> egui::Color32 {
    if chosen {
        ui.painter().rect_filled(rect, radius, row.look.accent);
        return row.look.on_accent;
    }
    if hovered {
        ui.painter().rect_filled(rect, radius, row.look.hover);
        return row.look.text;
    }
    row.look.muted
}

/// `‹ value ›`: the sides step, the middle (or Enter) opens the list.
fn stepper(ui: &mut Ui, row: &Row, names: &[String], current: Option<usize>, shown: &str) -> Option<usize> {
    let popup = row.id.with("list");
    let open = Popup::is_id_open(ui.ctx(), popup);
    let mut asked = match open {
        true => None,
        false => arrows(ui, row, current, names.len()),
    };
    let radius = ui.visuals().widgets.inactive.corner_radius;
    ui.painter().rect_filled(row.control, radius, row.look.control);
    let side = vec2(row.control.height(), row.control.height());
    let ends = [
        (Rect::from_min_size(row.control.min, side), "‹", false),
        (Rect::from_min_size(pos2(row.control.right() - side.x, row.control.top()), side), "›", true),
    ];
    let middle = row.control.shrink2(vec2(side.x, 0.0));
    let button = ui.interact(middle, row.id.with("open"), Sense::CLICK);
    let ink = match button.hovered() || open {
        true => row.look.text,
        false => row.look.text.gamma_multiply(0.9),
    };
    let font = look::body(ui);
    let value = row::elided(ui, shown, font.clone(), ink, middle.width() - 6.0);
    ui.painter().galley(middle.center() - value.size() / 2.0, value, ink);
    for (rect, sign, forward) in ends {
        let end = ui.interact(rect, row.id.with(("end", forward)), Sense::CLICK);
        if end.clicked() {
            asked = neighbour(current, names.len(), forward);
        }
        let ink = segment_fill(ui, row, rect, radius, false, end.hovered());
        let font = FontId::proportional(font.size * 1.3);
        ui.painter().text(rect.center() - vec2(0.0, 1.0), egui::Align2::CENTER_CENTER, sign, font, ink);
    }
    let enter = row.focused && !open && ui.input(|i| i.key_pressed(Key::Enter));
    if button.clicked() || enter {
        ui.data_mut(|data| data.insert_temp(popup, current.unwrap_or(0)));
        Popup::toggle_id(ui.ctx(), popup);
        return asked;
    }
    if open {
        asked = choices(ui, row, popup, names, current).or(asked);
    }
    asked
}

/// The open list. The row keeps the focus: up and down move the mark, Enter takes it, Escape (B) closes the list.
fn choices(ui: &mut Ui, row: &Row, popup: Id, names: &[String], current: Option<usize>) -> Option<usize> {
    let last = names.len().saturating_sub(1);
    let mut mark: usize = ui.data(|data| data.get_temp(popup)).unwrap_or(0).min(last);
    let mut asked = None;
    let mut moved = false;
    if row.focused {
        let filter = EventFilter { horizontal_arrows: true, vertical_arrows: true, escape: true, tab: true };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(row.id, filter));
        let press = |key| ui.input(|i| i.key_pressed(key));
        let before = mark;
        mark = match (press(Key::ArrowUp), press(Key::ArrowDown), press(Key::PageUp), press(Key::PageDown)) {
            (true, ..) => mark.saturating_sub(1),
            (_, true, ..) => (mark + 1).min(last),
            (_, _, true, _) => mark.saturating_sub(10),
            (_, _, _, true) => (mark + 10).min(last),
            _ => mark,
        };
        moved = mark != before;
        if press(Key::Enter) {
            asked = Some(mark);
        }
        if press(Key::Escape) {
            Popup::close_id(ui.ctx(), popup);
        }
        ui.data_mut(|data| data.insert_temp(popup, mark));
    }
    let height = look::row_height(ui) * 0.95;
    Popup::new(popup, ui.ctx().clone(), row.control, ui.layer_id())
        .open_memory(None)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .width(row.control.width())
        .show(|ui| {
            egui::ScrollArea::vertical().max_height(height * 11.5).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (at, name) in names.iter().enumerate() {
                    let (_, rect) = ui.allocate_space(vec2(row.control.width(), height));
                    let entry = ui.interact(rect, popup.with(at), Sense::CLICK);
                    if entry.clicked() {
                        asked = Some(at);
                    }
                    let marked = row.focused && at == mark;
                    if marked || entry.hovered() {
                        ui.painter().rect_filled(rect, 3.0, row.look.hover);
                    }
                    if marked && moved {
                        ui.scroll_to_rect(rect, None);
                    }
                    let ink = match current == Some(at) {
                        true => row.look.accent,
                        false => row.look.text,
                    };
                    let text = row::elided(ui, name, look::body(ui), ink, rect.width() - 16.0);
                    ui.painter().galley(pos2(rect.left() + 8.0, rect.center().y - text.size().y / 2.0), text, ink);
                }
            });
        });
    if asked.is_some() {
        Popup::close_id(ui.ctx(), popup);
    }
    asked
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn stepping_goes_round_and_enters_from_an_unknown_value() {
        assert_eq!(neighbour(Some(2), 3, true), Some(0));
        assert_eq!(neighbour(Some(0), 3, false), Some(2));
        assert_eq!(neighbour(None, 3, true), Some(0));
        assert_eq!(neighbour(None, 0, true), None);
    }

    #[test]
    fn setting_names_read_as_words() {
        assert_eq!(words("very-high"), "Very high");
        assert_eq!(words("off"), "Off");
        assert_eq!(words("smaa"), "SMAA");
    }
}

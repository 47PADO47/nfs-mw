//! Rows that hold one value: a switch, a slider, a line of text.
use std::ops::RangeInclusive;

use egui::emath::Numeric;
use egui::{CornerRadius, EventFilter, Key, Rect, Sense, Stroke, StrokeKind, TextStyle, Ui, pos2, vec2};

use super::row::{self, Row, Spec};
use super::{look, with};

/// A row that is on or off. `default`: the value the row can go back to; `None` for one that has none.
pub(crate) fn toggle(ui: &mut Ui, label: &str, value: &mut bool, default: impl Into<Option<bool>>, help: &str) -> bool {
    let default = default.into();
    let changed = default.is_some_and(|default| default != *value);
    let spec = Spec { label, help, changed, focusable: true };
    let Some(row) = row::begin(ui, &spec) else { return false };
    let before = *value;
    if row.focused {
        keep_sideways(ui, &row);
        let (left, right) = ui.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight)));
        *value = (*value || right) && !left;
    }
    if row.response.clicked() {
        *value = !*value;
    }
    if row.reset {
        *value = default.unwrap_or(*value);
    }
    switch(ui, row.control, row.look, *value);
    *value != before
}

/// The switch at the right of its row.
pub(super) fn switch(ui: &Ui, control: Rect, look: look::Look, on: bool) -> Rect {
    let height = (control.height() * 0.72).round();
    let size = vec2(height * 1.85, height);
    let rect = Rect::from_min_size(pos2(control.right() - size.x, control.center().y - height / 2.0), size);
    let radius = CornerRadius::same((height / 2.0) as u8);
    let (fill, knob, at) = match on {
        true => (look.accent, look.on_accent, rect.right() - height / 2.0),
        false => (look.control, look.muted, rect.left() + height / 2.0),
    };
    ui.painter().rect(rect, radius, fill, Stroke::new(1.0, look.line), StrokeKind::Inside);
    ui.painter().circle_filled(pos2(at, rect.center().y), height / 2.0 - 3.0, knob);
    rect
}

/// Left and right belong to the row, not to the focus.
pub(super) fn keep_sideways(ui: &Ui, row: &Row) {
    let filter = EventFilter { horizontal_arrows: true, ..Default::default() };
    ui.memory_mut(|memory| memory.set_focus_lock_filter(row.id, filter));
}

/// How a slider moves and what it shows.
#[derive(Clone, Copy, Default)]
pub(crate) struct Fmt {
    suffix: &'static str,
    log: bool,
    decimals: Option<usize>,
    text: Option<fn(f64) -> String>,
}

impl Fmt {
    pub(crate) const NUMBER: Self = Self { suffix: "", log: false, decimals: None, text: None };
    pub(crate) const PERCENT: Self = Self::unit("%");
    pub(crate) const METRES: Self = Self::unit(" m");
    pub(crate) const SECONDS: Self = Self::unit(" s");
    pub(crate) const TIMES: Self = Self::unit("×");

    pub(crate) const fn unit(suffix: &'static str) -> Self {
        Self { suffix, ..Self::NUMBER }
    }

    /// Equal steps of the slider multiply the value.
    pub(crate) const fn log(self) -> Self {
        Self { log: true, ..self }
    }

    /// The value in words of its own.
    pub(crate) const fn shown(text: fn(f64) -> String) -> Self {
        Self { text: Some(text), ..Self::NUMBER }
    }

    fn write(self, value: f64, decimals: usize) -> String {
        match self.text {
            Some(text) => text(value),
            None => format!("{value:.decimals$}{}", self.suffix),
        }
    }
}

/// The range of a slider, in the numbers it draws with.
#[derive(Clone, Copy)]
struct Scale {
    min: f64,
    max: f64,
    log: bool,
    whole: bool,
    decimals: usize,
}

impl Scale {
    fn new<N: Numeric>(range: &RangeInclusive<N>, fmt: Fmt) -> Self {
        let (min, max) = (range.start().to_f64(), range.end().to_f64());
        let span = (max - min).abs();
        let decimals = match (N::INTEGRAL, fmt.decimals) {
            (true, _) => 0,
            (false, Some(decimals)) => decimals,
            (false, None) if span >= 200.0 => 0,
            (false, None) if span >= 10.0 => 1,
            (false, None) => 2,
        };
        Self { min, max, log: fmt.log && min > 0.0, whole: N::INTEGRAL, decimals }
    }

    /// Where `value` is, 0 to 1.
    fn place(self, value: f64) -> f64 {
        let place = match self.log {
            true => (value.max(self.min) / self.min).ln() / (self.max / self.min).ln(),
            false => (value - self.min) / (self.max - self.min),
        };
        match place.is_finite() {
            true => place.clamp(0.0, 1.0),
            false => 0.0,
        }
    }

    fn value(self, place: f64) -> f64 {
        let place = place.clamp(0.0, 1.0);
        let value = match self.log {
            true => self.min * (self.max / self.min).powf(place),
            false => self.min + (self.max - self.min) * place,
        };
        self.tidy(value)
    }

    /// The value as it is shown, so what is read is what is set.
    fn tidy(self, value: f64) -> f64 {
        let unit = 10f64.powi(self.decimals as i32);
        ((value * unit).round() / unit).clamp(self.min, self.max)
    }

    /// `steps` presses of an arrow from `value`: a fortieth of the range each, at least the smallest shown step.
    fn step(self, value: f64, steps: f64) -> f64 {
        let moved = self.value(self.place(value) + steps / 40.0);
        let least = match self.whole {
            true => 1.0,
            false => 10f64.powi(-(self.decimals as i32)),
        };
        match (moved - value).abs() < least {
            true => self.tidy(value + least * steps.signum()),
            false => moved,
        }
    }
}

/// A row with a number on a bar. Drag the bar, or use the arrows; a double click on the number (or Enter) types one.
pub(crate) fn slider<N: Numeric>(
    ui: &mut Ui,
    label: &str,
    value: &mut N,
    range: RangeInclusive<N>,
    default: impl Into<Option<N>>,
    fmt: Fmt,
    help: &str,
) -> bool {
    let default = default.into();
    let spec = Spec { label, help, changed: default.is_some_and(|default| default != *value), focusable: true };
    let Some(row) = row::begin(ui, &spec) else { return false };
    let scale = Scale::new(&range, fmt);
    let before = value.to_f64();
    let mut asked = None;
    if row.focused {
        keep_sideways(ui, &row);
        asked = keys(ui, scale, before);
    }
    let bar = bar_of(&row);
    let drag = ui.interact(bar.expand2(vec2(6.0, 8.0)), row.id.with("bar"), Sense::CLICK | Sense::DRAG);
    if (drag.dragged() || drag.clicked())
        && let Some(at) = drag.interact_pointer_pos()
    {
        asked = Some(scale.value(f64::from((at.x - bar.left()) / bar.width())));
    }
    if let Some(typed) = typed(ui, &row, scale, before, fmt) {
        asked = Some(scale.tidy(typed));
    }
    if let Some(default) = default.filter(|_| row.reset) {
        *value = default;
        asked = None;
    }
    if let Some(asked) = asked {
        *value = N::from_f64(asked);
    }
    paint_bar(ui, &row, bar, scale, value.to_f64(), default.map(Numeric::to_f64));
    value.to_f64() != before
}

fn keys(ui: &Ui, scale: Scale, value: f64) -> Option<f64> {
    let steps = ui.input(|i| {
        let presses = |key| i.num_presses(key) as f64;
        presses(Key::ArrowRight) - presses(Key::ArrowLeft) + 8.0 * (presses(Key::PageDown) - presses(Key::PageUp))
    });
    (steps != 0.0).then(|| scale.step(value, steps))
}

/// The room for the number at the right of a slider.
fn number_width(row: &Row) -> f32 {
    (row.control.height() * 3.0).min(row.control.width() * 0.4)
}

fn bar_of(row: &Row) -> Rect {
    let right = row.control.right() - number_width(row);
    Rect::from_min_max(
        pos2(row.control.left(), row.control.center().y - 2.5),
        pos2(right, row.control.center().y + 2.5),
    )
}

fn paint_bar(ui: &Ui, row: &Row, bar: Rect, scale: Scale, value: f64, default: Option<f64>) {
    let at = |value: f64| bar.left() + bar.width() * scale.place(value) as f32;
    ui.painter().rect_filled(bar, 2.5, row.look.hover);
    let done = Rect::from_min_max(bar.min, pos2(at(value), bar.bottom()));
    ui.painter().rect_filled(done, 2.5, row.look.accent);
    if let Some(default) = default {
        let x = at(default);
        ui.painter().vline(x, bar.top() - 3.0..=bar.bottom() + 3.0, Stroke::new(1.0, row.look.faint));
    }
    ui.painter().circle_filled(pos2(at(value), bar.center().y), 6.5, row.look.text);
}

/// The number of a slider: shown, or typed over. Returns the number typed.
fn typed(ui: &mut Ui, row: &Row, scale: Scale, value: f64, fmt: Fmt) -> Option<f64> {
    let id = row.id.with("typed");
    let place =
        Rect::from_min_max(pos2(row.control.right() - number_width(row) + 8.0, row.control.top()), row.control.max);
    let editing: Option<String> = ui.data(|data| data.get_temp(id));
    let Some(mut text) = editing else {
        let number = ui.interact(place, id.with("number"), Sense::CLICK);
        let shown = fmt.write(value, scale.decimals);
        let font = TextStyle::Body.resolve(ui.style());
        ui.painter().text(place.right_center(), egui::Align2::RIGHT_CENTER, shown, font, row.look.text);
        let pad = with(ui.ctx(), |state| state.pad);
        let enter = row.focused && !pad && ui.input(|i| i.key_pressed(Key::Enter));
        if number.double_clicked() || enter {
            ui.data_mut(|data| data.insert_temp(id, format!("{value:.*}", scale.decimals)));
        }
        return None;
    };
    let field = ui.put(place, look::field(&mut text).id(id.with("field")).desired_width(place.width()));
    let first = id.with("asked");
    if ui.data_mut(|data| std::mem::replace(data.get_temp_mut_or_default::<bool>(first), true)) {
        if field.lost_focus() || !field.has_focus() {
            ui.data_mut(|data| {
                data.remove::<String>(id);
                data.remove::<bool>(first);
            });
            let cancelled = ui.input(|i| i.key_pressed(Key::Escape));
            return text.trim().parse().ok().filter(|_| !cancelled);
        }
    } else {
        field.request_focus();
    }
    ui.data_mut(|data| data.insert_temp(id, text));
    None
}

/// A row with a line of text. Returns true when it was finished (Enter, or the focus went elsewhere) and is not what it was.
pub(crate) fn text(ui: &mut Ui, label: &str, value: &mut String, hint: &str, help: &str) -> bool {
    let spec = Spec { label, help, changed: false, focusable: false };
    let Some(row) = row::begin(ui, &spec) else { return false };
    let edit = look::field(value).id(row.id.with("field")).hint_text(hint);
    let field = ui.put(row.control, edit.desired_width(row.control.width()).vertical_align(egui::Align::Center));
    field.lost_focus()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_always_moves_and_stays_in_range() {
        let whole = Scale::new(&(1u8..=10), Fmt::NUMBER);
        assert_eq!(whole.step(3.0, 1.0), 4.0);
        assert_eq!(whole.step(10.0, 1.0), 10.0);
        let fine = Scale::new(&(0.0f32..=0.1), Fmt::NUMBER);
        assert_eq!(fine.step(0.0, 1.0), 0.01);
        let log = Scale::new(&(10.0f32..=3600.0), Fmt::NUMBER.log());
        assert!(log.step(150.0, 1.0) > 150.0 && log.step(150.0, -1.0) < 150.0);
        assert!((log.value(log.place(150.0)) - 150.0).abs() < 1.0);
    }

    #[test]
    fn numbers_show_as_many_places_as_their_range_needs() {
        assert_eq!(Scale::new(&(0.0f32..=1.0), Fmt::NUMBER).decimals, 2);
        assert_eq!(Scale::new(&(0.0f32..=30.0), Fmt::NUMBER).decimals, 1);
        assert_eq!(Scale::new(&(0.0f32..=800.0), Fmt::NUMBER).decimals, 0);
        assert_eq!(Fmt::METRES.write(12.0, 1), "12.0 m");
    }
}

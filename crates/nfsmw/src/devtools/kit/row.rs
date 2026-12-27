//! The frame of a row: its place, its label, its focus, its help and its way back to the default.
use std::sync::Arc;

use egui::{Color32, FontId, Galley, Id, Key, Rect, Response, Sense, Ui, pos2, text::LayoutJob, vec2};

use super::{Help, State, keys, look, look::Look, names, section, with};

/// The share of a row its control takes, and the least it takes in points.
const CONTROL_SHARE: f32 = 0.56;
const CONTROL_MIN: f32 = 150.0;
/// The room between the label and the control, where the reset arrow sits.
const GUTTER: f32 = 28.0;
const PAD: f32 = 10.0;

/// What a row is, before it is drawn.
pub(super) struct Spec<'a> {
    pub label: &'a str,
    pub help: &'a str,
    /// The value is not the default: the row shows it and can go back.
    pub changed: bool,
    /// The keyboard can stop here.
    pub focusable: bool,
}

/// A row that was drawn, ready for its control.
pub(super) struct Row {
    pub id: Id,
    pub rect: Rect,
    /// Where the control goes, right of the label.
    pub control: Rect,
    pub response: Response,
    pub focused: bool,
    /// The default was asked for.
    pub reset: bool,
    pub look: Look,
}

impl State {
    /// Whether a row with these words belongs on the page, and the heading that waited for it.
    fn admit(&mut self, spec: &Spec<'_>) -> (bool, Option<String>) {
        let waiting = self.heading.clone().unwrap_or_default();
        let wanted = match &mut self.changed {
            Some(page) => page.admit(&waiting, spec),
            None => matches(&self.query, &[spec.label, spec.help, &waiting, names::former(spec.label)]),
        };
        if !wanted && !self.within {
            return (false, None);
        }
        self.rows += 1;
        (true, self.heading.take())
    }
}

/// Every word of `query` (lower case) is somewhere in `texts`, in American or British spelling.
pub(super) fn matches(query: &str, texts: &[&str]) -> bool {
    let american = |text: &str| text.to_lowercase().replace("colour", "color").replace("tyre", "tire");
    american(query).split_whitespace().all(|word| texts.iter().any(|text| american(text).contains(word)))
}

/// Place a row and draw its label. `None`: the search leaves it out.
pub(super) fn begin(ui: &mut Ui, spec: &Spec<'_>) -> Option<Row> {
    let ctx = ui.ctx().clone();
    let (shown, heading) = with(&ctx, |state| state.admit(spec));
    if !shown {
        return None;
    }
    if let Some(heading) = heading {
        section::draw_heading(ui, &heading);
    }
    let height = look::row_height(ui);
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), height));
    let id = with(&ctx, |state| state.id_of("row", spec.label));
    let sense = match spec.focusable {
        true => Sense::click(),
        false => Sense::hover(),
    };
    let response = ui.interact(rect, id, sense);
    let enabled = ui.is_enabled();
    if spec.focusable && enabled && with(&ctx, |state| std::mem::take(&mut state.focus_first)) {
        response.request_focus();
    }
    let focused = response.has_focus();
    let look = Look::of(ui.visuals());
    let hovered = ui.rect_contains_pointer(rect);
    frame(ui, rect, &look, hovered && spec.focusable, focused);
    help(&ctx, spec, enabled, hovered, focused);
    let width = (rect.width() * CONTROL_SHARE).max(CONTROL_MIN).min(rect.width() - PAD);
    let control = Rect::from_min_max(pos2(rect.right() - width, rect.top() + 3.0), rect.max - vec2(PAD, 3.0));
    let ink = match focused || spec.changed {
        true => look.text,
        false => look.text.gamma_multiply(0.86),
    };
    let room = control.left() - rect.left() - PAD - GUTTER;
    let label = elided(ui, spec.label, look::body(ui), ink, room);
    ui.painter().galley(pos2(rect.left() + PAD, rect.center().y - label.size().y / 2.0), label, ink);
    let reset = spec.changed && enabled && reset(ui, id, &control, &look, focused);
    Some(Row { id, rect, control, response, focused, reset, look })
}

/// The fill under the pointer or the focus, with a bar of the accent for the focus.
fn frame(ui: &Ui, rect: Rect, look: &Look, hovered: bool, focused: bool) {
    let radius = ui.visuals().widgets.inactive.corner_radius;
    if focused {
        ui.painter().rect_filled(rect, radius, look.accent.gamma_multiply(0.16));
        let bar = Rect::from_min_size(rect.min + vec2(0.0, 5.0), vec2(3.0, rect.height() - 10.0));
        ui.painter().rect_filled(bar, 2.0, look.accent);
        return;
    }
    if hovered {
        ui.painter().rect_filled(rect, radius, Color32::from_white_alpha(9));
    }
}

fn help(ctx: &egui::Context, spec: &Spec<'_>, enabled: bool, hovered: bool, focused: bool) {
    if !hovered && !focused {
        return;
    }
    with(ctx, |state| {
        let mut text = spec.help.to_owned();
        if let Some(needs) = state.needs.as_ref().filter(|_| !enabled) {
            text = match text.is_empty() {
                true => needs.clone(),
                false => format!("{needs} {text}"),
            };
        }
        let help = Some(Help { title: spec.label.to_owned(), text, changed: spec.changed });
        if hovered {
            state.hovered.clone_from(&help);
        }
        if focused {
            state.focused = help;
        }
    });
}

/// The arrow back to the default, and the keys that do the same on the row in focus.
fn reset(ui: &Ui, id: Id, control: &Rect, look: &Look, focused: bool) -> bool {
    let center = pos2(control.left() - GUTTER / 2.0 - 3.0, control.center().y);
    let place = Rect::from_center_size(center, vec2(22.0, control.height()));
    let arrow = ui.interact(place, id.with("reset"), Sense::CLICK);
    let ink = match arrow.hovered() {
        true => look.text,
        false => look.accent,
    };
    let font = FontId::proportional(look::body(ui).size);
    ui.painter().text(center, egui::Align2::CENTER_CENTER, "↺", font, ink);
    let pressed = focused && ui.input(|i| i.key_pressed(keys::RESET) || i.key_pressed(Key::Backspace));
    arrow.clicked() || pressed
}

/// `text` on one line of at most `width` points, cut with an ellipsis.
pub(super) fn elided(ui: &Ui, text: &str, font: FontId, ink: Color32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, ink);
    job.wrap.max_width = width.max(10.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}

/// A value to read, not to change.
pub(crate) fn stat(ui: &mut Ui, label: &str, value: &str) {
    let spec = Spec { label, help: "", changed: false, focusable: false };
    let Some(row) = begin(ui, &spec) else { return };
    let galley = elided(ui, value, egui::TextStyle::Monospace.resolve(ui.style()), row.look.muted, row.control.width());
    let at = pos2(row.control.right() - galley.size().x, row.rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, row.look.muted);
}

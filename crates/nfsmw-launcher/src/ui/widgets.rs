//! The pieces the pages are made of. Each can be reached with the arrow keys and pressed with Enter, so a controller works too.

use std::sync::Arc;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    Align2, Color32, FontId, Frame, Galley, Margin, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui,
    Vec2, pos2, vec2,
};

use super::theme::{self, CAUTION, DANGER, EMBER, GOOD, INK, QUIET, SIGNAL, TEXT};

/// How far a slanted side leans, per point of height.
const LEAN: f32 = 0.26;

/// One line of leaning capitals.
pub fn slanted(ui: &Ui, text: &str, font: FontId, colour: Color32) -> Arc<Galley> {
    let format = TextFormat { font_id: font, color: colour, italics: true, ..TextFormat::default() };
    ui.painter().layout_job(LayoutJob::single_section(text.to_uppercase(), format))
}

fn fit_slanted(ui: &Ui, text: &str, size: f32, colour: Color32, width: f32) -> Arc<Galley> {
    let galley = slanted(ui, text, theme::display(size), colour);
    if galley.size().x <= width || width <= 0.0 {
        return galley;
    }
    slanted(ui, text, theme::display((size * width / galley.size().x).max(12.0)), colour)
}

/// The corners of a slanted bar.
fn corners(rect: Rect) -> [Pos2; 4] {
    let lean = rect.height() * LEAN;
    [
        pos2(rect.left() + lean, rect.top()),
        pos2(rect.right(), rect.top()),
        pos2(rect.right() - lean, rect.bottom()),
        pos2(rect.left(), rect.bottom()),
    ]
}

pub fn bar(painter: &Painter, rect: Rect, colour: Color32) {
    painter.add(Shape::convex_polygon(corners(rect).to_vec(), colour, Stroke::NONE));
}

pub fn bar_outline(painter: &Painter, rect: Rect, stroke: Stroke) {
    painter.add(Shape::closed_line(corners(rect).to_vec(), stroke));
}

/// A slanted bar that runs from one colour to another.
pub fn bar_blend(painter: &Painter, rect: Rect, from: Color32, to: Color32) {
    let mut mesh = Mesh::default();
    let [a, b, c, d] = corners(rect);
    for (corner, colour) in [(a, from), (b, to), (c, to), (d, from)] {
        mesh.colored_vertex(corner, colour);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(mesh);
}

/// A page's title with a brush stroke under it.
pub fn title(ui: &mut Ui, text: impl AsRef<str>) {
    let text = text.as_ref();
    let galley = slanted(ui, text, theme::display(40.0), TEXT);
    let size = galley.size();
    let (rect, _) = ui.allocate_exact_size(vec2(size.x.max(120.0) + 20.0, size.y + 12.0), Sense::hover());
    ui.painter().galley(rect.min, galley, TEXT);
    let under = rect.top() + size.y + 1.0;
    let width = size.x.max(90.0);
    // Three thin strokes that do not quite meet, as a brush leaves them.
    for (from, to, down, thick) in [(0.0, 0.97, 0.0, 3.4), (0.03, 1.02, 3.1, 1.6), (0.10, 0.72, 5.2, 0.9)] {
        let (left, right) = (rect.left() + width * from, rect.left() + width * to);
        bar_blend(
            ui.painter(),
            Rect::from_min_max(pos2(left, under + down), pos2(right, under + down + thick)),
            SIGNAL,
            EMBER.gamma_multiply(0.55),
        );
    }
}

/// The name of a part of a page.
pub fn section(ui: &mut Ui, text: impl AsRef<str>) {
    let text = text.as_ref();
    ui.add_space(4.0);
    let galley = fit_slanted(ui, text, 20.0, SIGNAL, ui.available_width() - 14.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y + 2.0), Sense::hover());
    let end = rect.left() + galley.size().x + 12.0;
    ui.painter().galley(rect.min, galley, SIGNAL);
    if end < rect.right() {
        ui.painter().hline(end..=rect.right(), rect.center().y, Stroke::new(1.0, theme::rule()));
    }
}

pub fn text(ui: &mut Ui, text: impl Into<String>) {
    ui.label(eframe::egui::RichText::new(text).font(theme::body(16.0)).color(TEXT));
}

pub fn quiet(ui: &mut Ui, text: impl Into<String>) {
    ui.label(eframe::egui::RichText::new(text).font(theme::body(14.5)).color(QUIET));
}

pub fn strong(ui: &mut Ui, text: impl Into<String>) {
    ui.label(eframe::egui::RichText::new(text).font(theme::strong(17.0)).color(TEXT));
}

/// How something stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Good,
    Caution,
    Bad,
    Off,
}

impl Mark {
    pub fn of(good: bool) -> Self {
        if good { Mark::Good } else { Mark::Caution }
    }

    pub fn colour(self) -> Color32 {
        match self {
            Mark::Good => GOOD,
            Mark::Caution => CAUTION,
            Mark::Bad => DANGER,
            Mark::Off => QUIET,
        }
    }

    /// Draw it: a tick, an exclamation mark, a cross or a dash, so that it does not depend on the colour.
    pub fn paint(self, painter: &Painter, centre: Pos2) {
        let stroke = Stroke::new(2.2, self.colour());
        let line = |from: (f32, f32), to: (f32, f32)| {
            painter.line_segment([centre + vec2(from.0, from.1), centre + vec2(to.0, to.1)], stroke);
        };
        match self {
            Mark::Good => {
                line((-6.0, 0.0), (-1.5, 4.5));
                line((-1.5, 4.5), (6.5, -5.0));
            }
            Mark::Caution => {
                line((0.0, -6.5), (0.0, 1.5));
                painter.circle_filled(centre + vec2(0.0, 5.5), 1.6, self.colour());
            }
            Mark::Bad => {
                line((-5.0, -5.0), (5.0, 5.0));
                line((5.0, -5.0), (-5.0, 5.0));
            }
            Mark::Off => line((-5.0, 0.0), (5.0, 0.0)),
        }
    }
}

/// A line with a mark in front of it.
pub fn marked(ui: &mut Ui, mark: Mark, line: impl AsRef<str>) {
    let line = line.as_ref();
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
        mark.paint(ui.painter(), rect.center());
        // In a line of its own, so that a long one goes on below.
        ui.vertical(|ui| text(ui, line));
    });
}

/// How loud a button is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// The one thing to do here.
    Main,
    Plain,
    Danger,
}

pub fn button(ui: &mut Ui, tone: Tone, label: impl AsRef<str>) -> Response {
    button_sized(ui, tone, label, 18.0)
}

pub fn button_sized(ui: &mut Ui, tone: Tone, label: impl AsRef<str>, size: f32) -> Response {
    let label = label.as_ref();
    let enabled = ui.is_enabled();
    let ink = match (tone, enabled) {
        (Tone::Main, true) => INK,
        (Tone::Danger, true) => theme::DANGER,
        _ => TEXT,
    };
    let galley = fit_slanted(ui, label, size, ink, ui.max_rect().width() - size * 2.4);
    let wanted = vec2(galley.size().x + size * 2.4, galley.size().y + size * 0.72);
    let (rect, response) = ui.allocate_exact_size(wanted, Sense::click());
    let lit = enabled && (response.hovered() || response.has_focus());
    let painter = ui.painter();
    match tone {
        Tone::Main if enabled => {
            let glow = if lit { 1.0 } else { 0.92 };
            bar_blend(painter, rect, SIGNAL.gamma_multiply(glow), EMBER.gamma_multiply(glow));
            if lit {
                bar_outline(painter, rect.expand(3.0), Stroke::new(1.5, TEXT));
            }
        }
        _ => {
            let edge = if tone == Tone::Danger { DANGER } else { SIGNAL };
            bar(painter, rect, if lit { edge.gamma_multiply(0.28) } else { theme::raised() });
            bar_outline(painter, rect, Stroke::new(1.2, if lit { edge } else { theme::rule() }));
        }
    }
    let at = rect.center() - galley.size() / 2.0;
    painter.galley(at, galley, ink);
    named(&response, eframe::egui::WidgetType::Button, label);
    response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand)
}

/// Tell a screen reader what it is.
fn named(response: &Response, kind: eframe::egui::WidgetType, label: &str) {
    response.widget_info(|| eframe::egui::WidgetInfo::labeled(kind, true, label));
}

/// One line of the menu on the left.
pub fn menu_item(ui: &mut Ui, label: &str, selected: bool, note: Option<Mark>) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(268.0, 48.0), Sense::click());
    let lit = response.hovered() || response.has_focus();
    let painter = ui.painter();
    if selected {
        bar_blend(painter, Rect::from_min_max(rect.min + vec2(16.0, 3.0), rect.max - vec2(0.0, 3.0)), SIGNAL, EMBER);
        bar(
            painter,
            Rect::from_min_max(rect.min + vec2(0.0, 3.0), pos2(rect.left() + 18.0, rect.bottom() - 3.0)),
            SIGNAL,
        );
    }
    if lit && !selected {
        bar(
            painter,
            Rect::from_min_max(rect.min + vec2(16.0, 3.0), rect.max - vec2(0.0, 3.0)),
            SIGNAL.gamma_multiply(0.20),
        );
    }
    if response.has_focus() {
        let around = Rect::from_min_max(rect.min + vec2(16.0, 3.0), rect.max - vec2(0.0, 3.0)).expand(3.0);
        bar_outline(painter, around, Stroke::new(1.5, TEXT));
    }
    let colour = if selected { INK } else { TEXT };
    let margin = match note.is_some() && !selected {
        true => 40.0,
        false => 10.0,
    };
    let galley = fit_slanted(ui, label, 27.0, colour, rect.width() - 38.0 - margin);
    painter.galley(pos2(rect.left() + 38.0, rect.center().y - galley.size().y / 2.0), galley, colour);
    if let Some(mark) = note.filter(|_| !selected) {
        mark.paint(painter, pos2(rect.right() - 24.0, rect.center().y));
    }
    named(&response, eframe::egui::WidgetType::SelectableLabel, label);
    response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand)
}

/// A switch. Gives whether it was pressed.
pub fn switch(ui: &mut Ui, label: &str, on: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(46.0, 22.0), Sense::click());
    let painter = ui.painter();
    bar(painter, rect, if on { SIGNAL.gamma_multiply(0.42) } else { theme::raised() });
    let lit = response.hovered() || response.has_focus();
    let edge = if response.has_focus() { TEXT } else { SIGNAL };
    bar_outline(painter, rect, Stroke::new(1.2, if lit { edge } else { theme::rule() }));
    let left = if on { rect.right() - 24.0 } else { rect.left() + 2.0 };
    let knob = Rect::from_min_size(pos2(left, rect.top() + 2.0), vec2(22.0, 18.0));
    bar(painter, knob, if on { SIGNAL } else { QUIET });
    response.widget_info(|| eframe::egui::WidgetInfo::selected(eframe::egui::WidgetType::Checkbox, true, on, label));
    response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand).clicked()
}

/// A switch with its label and what it does.
pub fn switch_row(ui: &mut Ui, label: impl AsRef<str>, help: impl AsRef<str>, on: bool) -> bool {
    let (label, help) = (label.as_ref(), help.as_ref());
    let row = ui.horizontal(|ui| {
        let pressed = switch(ui, label, on);
        strong(ui, label);
        pressed
    });
    if !help.is_empty() {
        quiet(ui, help);
    }
    row.inner
}

/// A few choices side by side. Gives the one that was pressed.
pub fn choices<'a>(ui: &mut Ui, labels: impl Iterator<Item = &'a str>, chosen: Option<usize>) -> Option<usize> {
    let mut pressed = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let max_width = ui.available_width().max(36.0);
        for (index, label) in labels.enumerate() {
            let on = chosen == Some(index);
            let colour = if on { INK } else { TEXT };
            let galley = ui.painter().layout(label.to_owned(), theme::strong(15.5), colour, max_width - 34.0);
            let size = vec2(galley.size().x + 34.0, (galley.size().y + 8.0).max(30.0));
            let (rect, response) = ui.allocate_exact_size(size, Sense::click());
            let lit = response.hovered() || response.has_focus();
            match on {
                true => bar_blend(ui.painter(), rect, SIGNAL, EMBER),
                false => bar(ui.painter(), rect, if lit { SIGNAL.gamma_multiply(0.25) } else { theme::raised() }),
            }
            if response.has_focus() {
                bar_outline(ui.painter(), rect.expand(1.5), Stroke::new(1.5, TEXT));
            }
            ui.painter().galley(rect.center() - galley.size() / 2.0, galley, colour);
            named(&response, eframe::egui::WidgetType::RadioButton, label);
            if response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand).clicked() && !on {
                pressed = Some(index);
            }
        }
    });
    pressed
}

/// Top-level tabs beside a page title. Gives the one that was pressed.
pub fn tabs<'a>(ui: &mut Ui, labels: impl Iterator<Item = &'a str>, chosen: usize) -> Option<usize> {
    let mut pressed = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let max_width = ui.available_width().max(120.0);
        for (index, label) in labels.enumerate() {
            let on = chosen == index;
            let colour = if on { INK } else { TEXT };
            let galley = fit_slanted(ui, label, 15.5, colour, max_width - 28.0);
            let size = vec2(galley.size().x + 28.0, (galley.size().y + 10.0).max(32.0));
            let (rect, response) = ui.allocate_exact_size(size, Sense::click());
            let lit = response.hovered() || response.has_focus();
            let painter = ui.painter();
            match on {
                true => bar_blend(painter, rect, SIGNAL, EMBER),
                false => {
                    bar(painter, rect, if lit { SIGNAL.gamma_multiply(0.25) } else { theme::raised() });
                    bar_outline(painter, rect, Stroke::new(1.1, if lit { SIGNAL } else { theme::rule() }));
                }
            }
            if response.has_focus() {
                bar_outline(painter, rect.expand(1.5), Stroke::new(1.5, TEXT));
            }
            painter.galley(rect.center() - galley.size() / 2.0, galley, colour);
            response.widget_info(|| {
                eframe::egui::WidgetInfo::selected(eframe::egui::WidgetType::RadioButton, true, on, label)
            });
            if response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand).clicked() && !on {
                pressed = Some(index);
            }
        }
    });
    pressed
}

/// A dark card.
pub fn card<R>(ui: &mut Ui, inside: impl FnOnce(&mut Ui) -> R) -> R {
    let frame =
        Frame::new().fill(theme::raised()).stroke(Stroke::new(1.0, theme::rule())).inner_margin(Margin::same(14));
    let shown = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        inside(ui)
    });
    shown.inner
}

/// How far a job is.
pub fn progress(ui: &mut Ui, part: Option<f32>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
    bar(ui.painter(), rect, theme::raised());
    let filled = match part {
        Some(part) => Rect::from_min_size(rect.min, vec2((rect.width() * part).max(8.0), rect.height())),
        // The size is not known: a piece that walks along.
        None => {
            let walk = ui.input(|input| input.time * 0.6).fract() as f32;
            Rect::from_min_size(
                rect.min + vec2(walk * rect.width() * 0.8, 0.0),
                vec2(rect.width() * 0.2, rect.height()),
            )
        }
    };
    bar_blend(ui.painter(), filled, SIGNAL, EMBER);
    bar_outline(ui.painter(), rect, Stroke::new(1.0, theme::rule()));
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}

/// Yellow and black stripes, over something that needs attention.
pub fn hazard(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 7.0), Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    let count = (rect.width() / 18.0).ceil() as i32 + 1;
    for index in 0..count {
        let left = rect.left() + index as f32 * 18.0 - 6.0;
        let lean = 7.0;
        let points = vec![
            pos2(left + lean, rect.top()),
            pos2(left + lean + 9.0, rect.top()),
            pos2(left + 9.0, rect.bottom()),
            pos2(left, rect.bottom()),
        ];
        painter.add(Shape::convex_polygon(points, SIGNAL.gamma_multiply(0.85), Stroke::NONE));
    }
}

/// A line of text that is cut with dots when it is too long.
pub fn line(ui: &Ui, at: Pos2, width: f32, text: &str, font: FontId, colour: Color32) {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, colour);
    job.wrap = eframe::egui::text::TextWrapping::truncate_at_width(width);
    let galley = ui.painter().layout_job(job);
    let at = Align2::LEFT_CENTER.anchor_size(at, galley.size()).min;
    ui.painter().galley(at, galley, colour);
}

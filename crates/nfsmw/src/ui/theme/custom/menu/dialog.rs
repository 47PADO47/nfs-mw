//! A question or a notice in the Custom look: the scene darkened, and a band across it that is solid behind the text
//! and fades to both sides, with a strip of barrier tape along its top, the title in the display face, the message
//! wrapped under it and the answers one under the other, the selected one on the accent slab. The same geometry serves
//! the drawing and the frontend's hit test ([`row_at`]).

use blackbox_ui::Rect;
use glam::Vec2;

use super::field::{self, Field};
use super::layout::MenuFrame;
use super::list::row_colour;
use super::shade::Kind;
use super::{Align, Parts};
use crate::ui::raster_text::{CUSTOM_LABEL_FONT_KEY, width_units};
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Rgba, Shape, clear, ease_out};
use crate::ui::theme::custom::text::{Label, Sizing};
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{MenuEntry, MenuList};

/// The plate's width, the room inside its edges and the rows' sizes, at scale 1 (the heights also grow with the text
/// size).
const WIDTH: f32 = 420.0;
const PAD: f32 = 26.0;
const TITLE_SIZE: f32 = 30.0;
const ANSWER_SIZE: f32 = 20.0;
/// The height of the tape along the top.
const TAPE: f32 = 6.0;
const TITLE_HEIGHT: f32 = 40.0;
const MESSAGE_SIZE: f32 = 13.0;
const LINE_PITCH: f32 = 18.0;
const MESSAGE_GAP: f32 = 16.0;
const ROW_PITCH: f32 = 32.0;
const ROW_GAP: f32 = 4.0;
/// The scrim's alpha over the screen.
const SCRIM: f32 = 0.66;
/// The darker ground under the hints: how far it reaches above their line, and its alpha.
const FOOT: f32 = 18.0;
const FOOT_DIM: f32 = 0.97;

/// Where the parts of a dialog are, worked out from its text and its number of answers.
#[derive(Clone, Debug, PartialEq)]
pub struct DialogFrame {
    pub plate: Rect,
    pub title_y: Option<f32>,
    pub lines: Vec<String>,
    /// The field the player types in, in place of the lines, and where it is.
    pub field: Option<(Field, Rect)>,
    pub first_line_y: f32,
    pub line_pitch: f32,
    pub rows_y: Vec<f32>,
    pub row_pitch: f32,
}

/// `message` cut into lines no wider than `room` units at `sizing`. `^` is the language table's line break.
pub(super) fn wrap(message: &str, room: f32, sizing: Sizing) -> Vec<String> {
    let scale = sizing.glyph_scale(MESSAGE_SIZE);
    let fits = |text: &str| width_units(CUSTOM_LABEL_FONT_KEY, text, scale).is_none_or(|width| width <= room);
    let mut lines = Vec::new();
    for paragraph in message.split('^') {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let longer = match line.is_empty() {
                true => word.to_owned(),
                false => format!("{line} {word}"),
            };
            if fits(&longer) || line.is_empty() {
                line = longer;
                continue;
            }
            lines.push(std::mem::replace(&mut line, word.to_owned()));
        }
        lines.push(line);
    }
    lines
}

impl DialogFrame {
    /// The dialog of a list in `frame`: its title, its message and `answers` answers, centred in the content box.
    pub fn of(frame: &MenuFrame, title: &str, message: &str, answers: usize) -> Self {
        let s = frame.scale();
        let sizing = frame.sizing();
        let width = (WIDTH * s).min(frame.safe().w);
        let pad = PAD * s;
        let typed = Field::of(message);
        let lines = match message.is_empty() || typed.is_some() {
            true => Vec::new(),
            false => wrap(message, width - 2.0 * pad, sizing),
        };
        let line_pitch = sizing.units(LINE_PITCH);
        let row_pitch = sizing.units(ROW_PITCH);
        let title_height = match title.is_empty() {
            true => 0.0,
            false => sizing.units(TITLE_HEIGHT),
        };
        let head = pad + title_height;
        let said = match typed {
            Some(_) => sizing.units(field::HEIGHT),
            None => lines.len() as f32 * line_pitch,
        };
        let body = said + MESSAGE_GAP * s;
        let height = head + body + answers as f32 * row_pitch + pad;
        let top = frame.safe().y - height / 2.0;
        let title_y = (!title.is_empty()).then_some(top + pad + sizing.units(TITLE_HEIGHT) / 2.0);
        let first_line_y = top + head + line_pitch / 2.0;
        let rows_top = top + head + body;
        let rows_y = (0..answers).map(|i| rows_top + (i as f32 + 0.5) * row_pitch).collect();
        let plate = Rect::new(frame.safe().x, top + height / 2.0, width, height);
        let place = Rect::new(plate.x, top + head + said / 2.0, width - 2.0 * pad, said);
        let field = typed.map(|field| (field, place));
        Self { plate, title_y, lines, field, first_line_y, line_pitch, rows_y, row_pitch }
    }

    /// The plate of the answer whose middle is at `y`.
    pub fn row_rect(&self, y: f32, scale: f32) -> Rect {
        let inset = PAD * scale / 2.0;
        Rect::new(self.plate.x, y, self.plate.w - 2.0 * inset, self.row_pitch - ROW_GAP * scale)
    }
}

/// The answer under a point of the screen, for a dialog list on a window `aspect` wide at `text_size`.
pub fn row_at(point: Vec2, list: &MenuList, aspect: f32, text_size: f32) -> Option<usize> {
    let frame = MenuFrame::new(aspect, text_size);
    let dialog = DialogFrame::of(&frame, &list.title, &list.message, list.entries.len());
    if !dialog.plate.contains(point.x, point.y) {
        return None;
    }
    dialog.rows_y.iter().position(|y| (point.y - y).abs() <= dialog.row_pitch / 2.0)
}

impl Parts<'_, '_> {
    /// The dialog: the scene darkened, a leaning band across it with a strip of tape along its top, the title, the
    /// message, the answers and the footer's hints. The band opens from its middle.
    pub(super) fn dialog(&mut self, list: &MenuList) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let dialog = DialogFrame::of(&frame, &list.title, &list.message, list.entries.len());
        let open = ease_out(self.pace().open, 0.16);
        let window = frame.window();
        let (ink, accent) = (self.colour(keys::INK, 1.0), self.colour(keys::ACCENT, 1.0));
        let plate = Rect::new(dialog.plate.x, dialog.plate.y, dialog.plate.w, dialog.plate.h * (0.6 + 0.4 * open));
        // The page under the dialog keeps its own hints, which must not show through the dialog's.
        let foot = edges(window.min_x(), frame.footer_y() - FOOT * s, window.max_x(), window.max_y());
        let clearing = edges(foot.min_x(), foot.min_y() - FOOT * s, foot.max_x(), foot.min_y());
        let dim = Shape::new()
            .upright()
            .slab(window, fade(ink, SCRIM))
            .down(clearing, clear(ink), fade(ink, FOOT_DIM))
            .slab(foot, fade(ink, FOOT_DIM));
        let [strength, ..] = self.shade(Kind::Dialog, [0.0; 4]);
        self.shape(dim.named(Kind::Dialog.name(), strength));
        let band = edges(window.min_x(), plate.min_y(), window.max_x(), plate.max_y());
        let (half, gone) = (Rect::new(0.0, plate.y, 0.0, plate.h), clear(ink));
        let solid = fade(ink, 0.97 * open);
        let edge = 90.0 * s;
        let sheet = Shape::new()
            .across(edges(band.min_x(), half.min_y(), plate.min_x() - edge, half.max_y()), gone, fade(ink, 0.35 * open))
            .across(
                edges(plate.min_x() - edge, half.min_y(), plate.min_x(), half.max_y()),
                fade(ink, 0.35 * open),
                solid,
            )
            .slab(plate, solid)
            .across(
                edges(plate.max_x(), half.min_y(), plate.max_x() + edge, half.max_y()),
                solid,
                fade(ink, 0.35 * open),
            )
            .across(
                edges(plate.max_x() + edge, half.min_y(), band.max_x(), half.max_y()),
                fade(ink, 0.35 * open),
                gone,
            );
        self.shape(sheet);
        let strip = Rect::new(plate.x, plate.min_y(), plate.w + edge, TAPE * s);
        self.shape(tape(strip, fade(accent, open), fade(ink, open)));
        let left = plate.min_x() + PAD * s;
        let shown = ease_out(self.pace().open - 0.04, 0.14);
        if let Some(y) = dialog.title_y {
            let room = plate.w - 2.0 * PAD * s;
            let heading = Label::stencil(list.title.to_uppercase(), TITLE_SIZE).fitted(room, sizing).opacity(shown);
            self.text(heading, (left, y), Align::Left);
        }
        for (i, line) in dialog.lines.iter().enumerate() {
            let y = dialog.first_line_y + i as f32 * dialog.line_pitch;
            let text = Label::label(line.clone(), MESSAGE_SIZE).colour(keys::TEXT).opacity(0.86 * shown);
            self.text(text, (left, y), Align::Left);
        }
        if let Some((field, rect)) = &dialog.field {
            self.field(field, *rect, shown);
        }
        for (i, (entry, y)) in list.entries.iter().zip(&dialog.rows_y).enumerate() {
            self.answer(entry, i == list.selected, dialog.row_rect(*y, s), shown);
        }
        self.footer(&list.hints);
    }

    /// One answer: a slab, the accent's for the selected one, and its text in the middle.
    fn answer(&mut self, entry: &MenuEntry, selected: bool, rect: Rect, shown: f32) {
        match selected {
            true => self.selection(rect),
            false => {
                let idle = self.colour(keys::TEXT, 0.07 * shown);
                self.shape(Shape::new().slab(rect, idle));
            }
        }
        let (colour, alpha) = row_colour(entry, selected);
        let label = Label::display(entry.label.to_uppercase(), ANSWER_SIZE).colour(colour).opacity(alpha * shown);
        self.text(label.fitted(rect.w * 0.92, self.frame().sizing()), (rect.x, rect.y), Align::Centre);
    }
}

/// A strip of barrier tape over `rect`: leaning blocks of `on` and `off`.
pub(super) fn tape(rect: Rect, on: Rgba, off: Rgba) -> Shape {
    let block = rect.h * 2.4;
    let count = (rect.w / block).floor().max(1.0) as usize;
    let width = rect.w / count as f32;
    let mut strip = Shape::new();
    for i in 0..count {
        let x = rect.min_x() + (i as f32 + 0.5) * width;
        // The strip fades out at both ends.
        let along = (i as f32 + 0.5) / count as f32;
        let alpha = (along.min(1.0 - along) * 6.0).min(1.0);
        strip = strip.slab(Rect::new(x, rect.y, width, rect.h), fade([on, off][i % 2], alpha));
    }
    strip
}

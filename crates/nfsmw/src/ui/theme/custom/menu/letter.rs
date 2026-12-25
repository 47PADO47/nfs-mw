//! An open message of the inbox (`MenuStyle::Letter`): the subject as the page's title, and under it the sender and the
//! text on a dark sheet where the inbox had its rows. The sheet is as tall as the text; a text longer than the screen has
//! room for scrolls by lines.

use blackbox_ui::{DEFAULT_Z, Rect};

use super::dialog::wrap;
use super::layout::MenuFrame;
use super::{Align, Parts};
use crate::ui::theme::MenuList;
use crate::ui::theme::custom::notify::icon::icon;
use crate::ui::theme::custom::shape::{Shape, ease_out};
use crate::ui::theme::custom::text::Label;
use crate::ui::theme::custom::tokens::keys;

/// The sheet: its width, the room inside it, and the head with the sender over the text.
const WIDTH: f32 = 440.0;
const PAD: f32 = 18.0;
const HEAD: f32 = 30.0;
const SENDER_SIZE: f32 = 17.0;
const PICTOGRAM: f32 = 15.0;
/// The text's lines: their pitch, their size (what `wrap` measures at), and the most that show at once.
const LINE_PITCH: f32 = 19.0;
const LINE_SIZE: f32 = 13.0;
const LINES: usize = 10;
/// The strip of the accent down the sheet's left edge, and the scroll track at its right.
const STRIP: f32 = 3.5;
const TRACK: f32 = 3.0;

fn lines(text: &str, frame: &MenuFrame) -> Vec<String> {
    wrap(text, (WIDTH - 2.0 * PAD) * frame.scale(), frame.sizing())
}

/// How far down `text` scrolls, in lines, at `text_size` in a window `aspect` wide.
pub fn farthest(text: &str, aspect: f32, text_size: f32) -> usize {
    lines(text, &MenuFrame::new(aspect, text_size)).len().saturating_sub(LINES)
}

impl Parts<'_, '_> {
    pub(super) fn letter(&mut self, list: &MenuList) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let come = ease_out(self.pace().open - 0.04, 0.26);
        self.backdrop(list.style, frame.plate_left() + WIDTH * s, true);
        self.title(&list.title);

        let text = lines(&list.message, &frame);
        let first = (list.scroll.max(0.0) as usize).min(text.len().saturating_sub(LINES));
        let (pad, pitch) = (PAD * s, sizing.units(LINE_PITCH));
        let shown = text.len().clamp(1, LINES);
        let (left, top) = (frame.plate_left(), frame.list_top());
        let (width, height) = (WIDTH * s, 2.0 * pad + sizing.units(HEAD) + shown as f32 * pitch);
        let (ink, accent) = (self.colour(keys::INK, 0.80 * come), self.colour(keys::ACCENT, come));
        let sheet = Rect::new(left + width / 2.0, top + height / 2.0, width, height);
        let strip = Rect::new(left + STRIP * s / 2.0, top + height * come / 2.0, STRIP * s, height * come);
        self.shape(Shape::new().upright().slab(sheet, ink).slab(strip, accent));

        let x = left + pad;
        let y = top + pad + sizing.units(HEAD) * 0.3;
        if let Some(sender) = list.entries.first() {
            let side = PICTOGRAM * s;
            self.add(icon("message", Rect::new(x + side / 2.0, y, side, side), accent, DEFAULT_Z));
            let name = Label::display(sender.label.to_uppercase(), SENDER_SIZE).colour(keys::ACCENT);
            let room = width - 2.0 * pad - side - 8.0 * s;
            self.text(name.fitted(room, sizing).opacity(come), (x + side + 8.0 * s, y), Align::Left);
        }
        let body = top + pad + sizing.units(HEAD);
        for (i, line) in text.iter().skip(first).take(LINES).enumerate() {
            // The lines follow each other in, as if they were being sent.
            let come = ease_out(self.pace().open - 0.10 - i as f32 * 0.03, 0.22);
            let label = Label::label(line.clone(), LINE_SIZE).colour(keys::TEXT).opacity(0.92 * come);
            self.text(label, (x, body + (i as f32 + 0.5) * pitch), Align::Left);
        }
        if text.len() > LINES {
            let whole = LINES as f32 * pitch;
            let thumb = whole * LINES as f32 / text.len() as f32;
            let at = body + whole * first as f32 / text.len() as f32 + thumb / 2.0;
            let right = left + width - 8.0 * s;
            let (track, grip) = (self.colour(keys::TEXT, 0.12 * come), self.colour(keys::TEXT, 0.6 * come));
            let track = Shape::new().upright().slab(Rect::new(right, body + whole / 2.0, TRACK * s, whole), track);
            self.shape(track.slab(Rect::new(right, at, TRACK * s, thumb), grip));
        }
        self.footer(&list.hints);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{ASPECT, built, list, text_at, texts};
    use super::*;
    use crate::ui::theme::{ElementId, MenuEntry, MenuStyle};

    fn message(text: &str, scroll: f32) -> MenuList {
        MenuList {
            title: "Sonny is waiting".into(),
            entries: vec![MenuEntry::plain("Mia", true)],
            message: text.into(),
            scroll,
            ..list(MenuStyle::Letter, 0)
        }
    }

    #[test]
    fn a_message_shows_who_sent_it_and_its_text() {
        let nodes = built(ElementId::Sms, message("Meet me downtown.^Bring the car.", 0.0));
        let drawn = texts(&nodes);
        for text in ["SONNY IS WAITING", "MIA", "Meet me downtown.", "Bring the car."] {
            assert!(drawn.contains(&text), "{text:?} in {drawn:?}");
        }
        let y = |text: &str| text_at(&nodes, text).world.w_axis.y;
        assert!(y("MIA") < y("Meet me downtown.") && y("Meet me downtown.") < y("Bring the car."));
    }

    #[test]
    fn a_long_message_scrolls_to_its_last_line_and_no_farther() {
        let text: Vec<String> = (0..14).map(|i| format!("Line {i}")).collect();
        let text = text.join("^");
        assert_eq!(farthest(&text, ASPECT, 1.0), 4);
        assert_eq!(farthest("Short.", ASPECT, 1.0), 0);
        let nodes = built(ElementId::Sms, message(&text, 99.0));
        let drawn = texts(&nodes);
        assert!(drawn.contains(&"Line 13") && drawn.contains(&"Line 4") && !drawn.contains(&"Line 3"), "{drawn:?}");
    }
}

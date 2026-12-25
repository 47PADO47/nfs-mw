//! What the player is typing, in a dialog (a name, a licence plate). Such a dialog's message is a prompt and the text so
//! far, which ends in `_`, the caret (`frontend/name_entry.rs`). It is drawn as a field: the prompt in small capitals, the
//! text large under it with a caret that blinks, and a line of the accent along the foot.

use blackbox_ui::Rect;

use super::{Align, Parts};
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Shape, clear};
use crate::ui::theme::custom::text::{Label, size};
use crate::ui::theme::custom::tokens::{fade, keys};

/// The mark at the end of a text that is being typed.
const CARET: char = '_';
/// The field's height, the prompt's middle from its top, the text's size and the caret's, at scale 1 and text size 1.
pub(super) const HEIGHT: f32 = 58.0;
const PROMPT_Y: f32 = 8.0;
const TEXT_SIZE: f32 = 27.0;
const CARET_SIZE: (f32, f32) = (2.2, 21.0);
/// The caret's blinks per second, and the share of one it is lit.
const BLINKS: f32 = 1.4;
const LIT: f32 = 0.6;

/// A prompt and the text typed after it.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub prompt: String,
    pub text: String,
}

impl Field {
    /// The field `message` is, if a text is being typed in it.
    pub fn of(message: &str) -> Option<Self> {
        let typed = message.strip_suffix(CARET)?;
        let (prompt, text) = typed.rsplit_once(':').unwrap_or(("", typed));
        Some(Self { prompt: prompt.trim().to_owned(), text: text.trim_start().to_owned() })
    }
}

impl Parts<'_, '_> {
    /// `field` in `rect`, `shown` (0 to 1) of the way in.
    pub(super) fn field(&mut self, field: &Field, rect: Rect, shown: f32) {
        let (s, sizing) = (self.frame().scale(), self.frame().sizing());
        let prompt = Label::heading(field.prompt.to_uppercase(), size::NOTIFICATION_LINE).opacity(shown);
        self.text(prompt, (rect.min_x(), rect.min_y() + sizing.units(PROMPT_Y)), Align::Left);
        let foot = edges(rect.min_x(), rect.max_y() - 1.5 * s, rect.max_x(), rect.max_y());
        let (accent, ground) = (self.colour(keys::ACCENT, shown), self.colour(keys::TEXT, 0.08 * shown));
        let body = edges(rect.min_x(), rect.min_y() + sizing.units(2.0 * PROMPT_Y), rect.max_x(), foot.min_y());
        let lines = Shape::new().upright().down(body, clear(ground), ground).across(foot, accent, fade(accent, 0.25));
        self.shape(lines);
        let text = Label::display(field.text.clone(), TEXT_SIZE).fitted(rect.w - 12.0 * s, sizing).opacity(shown);
        let end = rect.min_x() + 6.0 * s + text.width(sizing);
        self.text(text, (rect.min_x() + 6.0 * s, body.y), Align::Left);
        // With motion reduction the clock stands still and the caret stays lit.
        if (self.pace().clock * BLINKS).fract() < LIT {
            let caret = Rect::new(end + 5.0 * s, body.y, CARET_SIZE.0 * s, sizing.units(CARET_SIZE.1));
            self.shape(Shape::new().slab(caret, accent));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Field;

    #[test]
    fn a_message_with_a_caret_is_a_prompt_and_what_was_typed() {
        let field = Field::of("Enter name: mwo_").expect("a caret");
        assert_eq!((field.prompt.as_str(), field.text.as_str()), ("Enter name", "mwo"));
        assert_eq!(Field::of("Enter name: _").expect("a caret").text, "", "nothing typed yet");
        assert_eq!(Field::of("Name: a_b_").expect("a caret").text, "a_b", "only the last mark is the caret");
        assert_eq!(Field::of("Quit the game?"), None);
    }
}

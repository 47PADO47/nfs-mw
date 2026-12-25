//! A race's message card in the `Banner` slot (`docs/specs/custom-hud/race.md`): "Six days later" alone on black, over a
//! stroke of paint, in the time the original's `SixDaysLater.fng` takes. The race's intro takes it down
//! (`scenes/world/race/intro.rs`).

use blackbox_ui::{LayoutCx, Rect};

use super::art;
use super::feed::CustomFeed;
use super::layout::window;
use super::parts::{Drawn, Parts, centred};
use super::shape::{Shape, deep, ease_out};
use super::text::Label;
use super::tokens::{Motion, keys, ramp};
use crate::hud::CARD_TEXT;
use crate::settings::hud::HudSettings;

/// The package's times, seconds: the black comes in, the words start, they are in, and they are gone.
const BLACK: f32 = 0.25;
const WORDS_FROM: f32 = 0.417;
const WORDS_IN: f32 = 0.17;
const WORDS_TO: f32 = 3.916;
const WORDS_OUT: f32 = 0.4;
/// The words' size, how far apart they start to end, and the stroke under them: its height, how far under their middle it
/// is and how far it runs past them.
const SIZE: f32 = 40.0;
const STROKE: f32 = 13.0;
const STROKE_DOWN: f32 = 26.0;
const STROKE_PAST: f32 = 46.0;
/// How long the stroke takes to be drawn.
const DRAWN: f32 = 0.6;

/// How much of the words shows `age` seconds after the card came up.
fn words(age: f32) -> f32 {
    ramp(age - WORDS_FROM, WORDS_IN) * (1.0 - ramp(age - (WORDS_TO - WORDS_OUT), WORDS_OUT))
}

/// The card, `age` seconds after it came up. It is at full strength whatever the HUD's opacity is.
pub fn draw(feed: &CustomFeed, age: f32, cx: &LayoutCx<'_>) -> Drawn {
    let settings = HudSettings { opacity: 1.0, ..feed.settings };
    let mut parts = Parts::new(cx, feed.frame().with_top_clearance(0.0).with_shown(1.0), &settings);
    let s = parts.scale();
    let whole = window(feed.screen);
    let black = [0, 0, 0, (255.0 * ramp(age, BLACK)).round() as u8];
    parts.shape(Shape::new().upright().slab(whole, black));
    let shown = words(age);
    if shown <= 0.0 {
        return parts.finish();
    }
    parts.fade(shown);
    let label = Label::stencil(CARD_TEXT, SIZE).justify(centred());
    let width = parts.width(&label);
    let drawn = match Motion::for_settings(&settings).pulse_moves {
        true => ease_out(age - WORDS_FROM, DRAWN),
        false => 1.0,
    };
    let full = width + STROKE_PAST * s;
    let left = whole.x - full / 2.0;
    let stroke = Rect::new(left + full * drawn / 2.0, whole.y + STROKE_DOWN * s, full * drawn, STROKE * s);
    let accent = parts.colour(keys::ACCENT, 1.0);
    let ends = [accent, deep(accent), deep(accent), accent];
    parts.shape(Shape::new().part_of(art::BRUSH, stroke, [0.0, 0.0, drawn, 1.0], ends));
    parts.bare(label, Rect::new(whole.x, whole.y, full, 2.0 * SIZE * s));
    parts.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::CARD_TICKS;

    #[test]
    fn the_words_come_after_the_black_and_are_gone_when_the_card_is() {
        assert_eq!([0.0, WORDS_FROM, CARD_TICKS / 1200.0].map(words), [0.0; 3]);
        assert_eq!([0.7, 2.0, 3.4].map(words), [1.0; 3]);
    }
}

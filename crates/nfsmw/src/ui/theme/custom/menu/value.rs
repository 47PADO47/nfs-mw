//! The value of a settings row, in its window at the right of the row: a dark slab, so a value reads the same on a
//! selected row and on an idle one. A value that left and right cycle sits between two chevrons (the one last pressed is
//! pushed outward for a moment); a value that only does something when pressed has none; a slider is a row of leaning
//! segments, like the HUD's, with its number at the right; the key list's two bindings are two key caps (`keys.rs`).

use blackbox_ui::{Rect, bounce};

use super::list::DISABLED;
use super::{Align, Parts};
use crate::i18n::fmt::percent;
use crate::ui::theme::custom::shape::{Shape, mix};
use crate::ui::theme::custom::text::{Label, size};
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{MenuEntry, MenuValue};

/// A slider's segments: how many, the gap between two, their height, and the room kept right of them for the number.
pub(super) const SEGMENTS: usize = 10;
const SEGMENT_GAP: f32 = 2.0;
const SEGMENT_HEIGHT: f32 = 8.0;
const NUMBER_ROOM: f32 = 48.0;
/// The room inside the window's ends, and between its edge and the row's.
const PAD: f32 = 14.0;
const WINDOW_INSET: f32 = 2.5;
/// The window's alpha on the selected row; an idle row's slat is dark enough by itself.
const WINDOW: f32 = 0.90;
/// A chevron's height and stroke.
const CHEVRON: (f32, f32) = (9.0, 2.2);
/// The alphas of an idle row's value and chevrons.
const IDLE_VALUE: f32 = 0.78;
const IDLE_CHEVRON: f32 = 0.30;

/// A balance: how many steps it has to each side, its height, and where its bar lies along the window.
const STEPS: i8 = 5;
const BALANCE_HEIGHT: f32 = 10.0;
const BALANCE: (f32, f32) = (0.07, 0.78);

/// How a value is drawn: whether its row is selected, whether it can be changed, and how far the row has come in.
#[derive(Clone, Copy)]
struct Shown {
    selected: bool,
    enabled: bool,
    come: f32,
}

impl Shown {
    fn text(self) -> f32 {
        let alpha = match (self.enabled, self.selected) {
            (false, _) => DISABLED,
            (true, true) => 1.0,
            (true, false) => IDLE_VALUE,
        };
        alpha * self.come
    }
}

impl Parts<'_, '_> {
    /// Draws the value of `entry` in its window on the row at `y`. `nudge` is `(forward, age)` of the last press on
    /// this row, and `come` how far the row has come in.
    pub(super) fn value(&mut self, entry: &MenuEntry, selected: bool, y: f32, nudge: Option<(bool, f32)>, come: f32) {
        let column = match entry.value {
            MenuValue::Song { .. } => super::jukebox::mode_column(self.frame(), y),
            _ => self.frame().value_column(y),
        };
        let shown = Shown { selected, enabled: entry.enabled, come };
        let keyed = matches!(entry.value, MenuValue::Keys { .. });
        if selected && !keyed && entry.value != MenuValue::None {
            let s = self.frame().scale();
            let window = Rect::new(column.x, y, column.w, column.h - 2.0 * WINDOW_INSET * s);
            let ink = self.colour(keys::INK, WINDOW * come);
            self.shape(Shape::new().slab(window, ink));
        }
        match &entry.value {
            MenuValue::None
            | MenuValue::Rival(_)
            | MenuValue::Headline(_)
            | MenuValue::Result(_)
            | MenuValue::Car(_)
            | MenuValue::Part(_) => {}
            MenuValue::Choice { text, arrows: true } => self.choice(text, column, shown, nudge),
            MenuValue::Song { text, .. } => {
                let inset = PAD * self.frame().scale();
                let mode = value_text(text).fitted(column.w - 2.0 * inset, self.frame().sizing());
                self.text(mode.opacity(shown.text()), (column.max_x() - inset, y), Align::Right);
            }
            MenuValue::Choice { text, arrows: false } => {
                let right = column.max_x() - PAD * self.frame().scale();
                self.text(value_text(text).opacity(shown.text()), (right, y), Align::Right);
            }
            MenuValue::Slider(level) => self.slider(*level, column, shown),
            MenuValue::Balance(level) => self.balance(*level, column, shown),
            MenuValue::Keys { primary, secondary, focus } => {
                let focus = selected.then_some(*focus).flatten();
                self.key_caps([primary.as_str(), secondary.as_str()], column, entry.enabled, focus, come);
            }
        }
    }

    /// A cycling value: the text in the window's middle, a chevron at each end, in the accent on the selected row.
    fn choice(&mut self, text: &str, column: Rect, shown: Shown, nudge: Option<(bool, f32)>) {
        let frame = self.frame();
        let s = frame.scale();
        let room = column.w - 2.0 * (PAD + CHEVRON.0 + 6.0) * s;
        let label = value_text(text).fitted(room, frame.sizing()).opacity(shown.text());
        self.text(label, (column.x, column.y), Align::Centre);
        let accent = self.colour(keys::ACCENT, shown.come);
        let push = |forward: bool| match nudge {
            Some((way, age)) if way == forward => bounce(age),
            _ => 0.0,
        };
        let colour = |forward: bool| match shown.selected && shown.enabled {
            true => mix(accent, [255; 4], push(forward).abs().min(1.0) * 0.6),
            false => fade(accent, IDLE_CHEVRON * shown.text()),
        };
        let inset = PAD * s;
        let chevrons = Shape::new()
            .chevron(
                (column.min_x() + inset - push(false), column.y),
                CHEVRON.0 * s,
                CHEVRON.1 * s,
                -1.0,
                colour(false),
            )
            .chevron((column.max_x() - inset + push(true), column.y), CHEVRON.0 * s, CHEVRON.1 * s, 1.0, colour(true));
        self.shape(chevrons);
    }

    /// A level from 0 to 100 as ten leaning segments that brighten towards the end, and the number.
    fn slider(&mut self, level: u8, column: Rect, shown: Shown) {
        let s = self.frame().scale();
        let left = column.min_x() + PAD * s;
        let width = column.w - (NUMBER_ROOM + 1.5 * PAD) * s;
        let gap = SEGMENT_GAP * s;
        let segment = (width - gap * (SEGMENTS - 1) as f32) / SEGMENTS as f32;
        let filled = filled_segments(level);
        let on = match shown.selected && shown.enabled {
            true => self.colour(keys::ACCENT, shown.come),
            false => self.colour(keys::TEXT, 0.8 * shown.text()),
        };
        let off = self.colour(keys::TEXT, 0.16 * shown.come);
        let mut bar = Shape::new();
        for i in 0..SEGMENTS {
            let x = left + i as f32 * (segment + gap) + segment / 2.0;
            let rect = Rect::new(x, column.y, segment, SEGMENT_HEIGHT * s);
            let lit = mix(on, fade([255; 4], f32::from(on[3]) / 255.0), 0.5 * i as f32 / SEGMENTS as f32);
            bar = bar.slab(rect, [off, lit][usize::from(i < filled)]);
        }
        self.shape(bar);
        let number = Label::numeric(percent(i64::from(level)), size::SETTING_ROW).opacity(shown.text());
        self.text(number, (column.max_x() - PAD * s, column.y), Align::Right);
    }
}

impl Parts<'_, '_> {
    /// A level round a middle: the steps from the middle to the level are lit, and a mark stands on the middle.
    fn balance(&mut self, level: i8, column: Rect, shown: Shown) {
        let s = self.frame().scale();
        let (from, to) = (column.min_x() + BALANCE.0 * column.w, column.min_x() + BALANCE.1 * column.w);
        let pitch = (to - from) / f32::from(2 * STEPS);
        let on = match shown.selected && shown.enabled {
            true => self.colour(keys::ACCENT, shown.come),
            false => self.colour(keys::TEXT, 0.8 * shown.text()),
        };
        let off = self.colour(keys::TEXT, 0.16 * shown.come);
        let mut bar = Shape::new();
        for i in 0..2 * STEPS {
            let step = i - STEPS;
            let lit = (level.min(0)..level.max(0)).contains(&step);
            let x = from + (f32::from(i) + 0.5) * pitch;
            let rect = Rect::new(x, column.y, pitch - SEGMENT_GAP * s, BALANCE_HEIGHT * s);
            bar = bar.slab(rect, [off, on][usize::from(lit)]);
        }
        let middle = Rect::new((from + to) / 2.0, column.y, 1.6 * s, (BALANCE_HEIGHT + 6.0) * s);
        self.shape(bar.slab(middle, self.colour(keys::TEXT, 0.9 * shown.text())));
        let number = match level {
            0 => "0".into(),
            level => format!("{level:+}"),
        };
        let number = Label::numeric(number, size::SETTING_ROW).opacity(shown.text());
        self.text(number, (column.max_x() - PAD * s, column.y), Align::Right);
    }
}

/// The level of a balance under a point `along` its window, or `None` beside its bar.
pub fn balance_at(along: f32) -> Option<i8> {
    let (from, to) = BALANCE;
    let at = (along - from) / (to - from);
    (-0.05..=1.05)
        .contains(&at)
        .then(|| (at * f32::from(2 * STEPS)).round() as i8 - STEPS)
        .map(|l| l.clamp(-STEPS, STEPS))
}

/// A value's text: capitals in the primary colour.
fn value_text(text: &str) -> Label {
    Label::label(text.to_uppercase(), size::SETTING_ROW).colour(keys::TEXT)
}

/// How many of the ten segments a level from 0 to 100 fills, to the nearest.
pub(super) fn filled_segments(level: u8) -> usize {
    (usize::from(level.min(100)) + 5) / 10
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_on_a_balance_sets_the_nearest_step() {
        assert_eq!(balance_at(BALANCE.0), Some(-STEPS));
        assert_eq!(balance_at((BALANCE.0 + BALANCE.1) / 2.0), Some(0));
        assert_eq!(balance_at(BALANCE.1), Some(STEPS));
        assert_eq!(balance_at(0.95), None, "the number");
    }

    #[test]
    fn a_level_fills_the_nearest_number_of_segments() {
        assert_eq!(filled_segments(0), 0);
        assert_eq!(filled_segments(4), 0);
        assert_eq!(filled_segments(5), 1);
        assert_eq!(filled_segments(80), 8);
        assert_eq!(filled_segments(100), SEGMENTS);
        assert_eq!(filled_segments(255), SEGMENTS, "a level past 100 fills the bar and no more");
    }
}

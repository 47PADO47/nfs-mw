//! The busted line of the HUD's generic message: up once when the player is busted, for the length of its script
//! (`docs/specs/hud-pursuit.md`, "Counter reactions").

use crate::hud::{Message, MessageKind};

/// Seconds the line is up: the length of its script.
const LINE_SECS: f32 = 3.2;
/// The first serial of the busted lines, apart from the race's and the takedown's.
const SERIAL_BASE: u32 = 0x7000_0000;
/// The game's word "BUSTED".
const LABEL: u32 = 0x532B_5186;

#[derive(Debug, Default)]
pub(in crate::scenes::world) struct BustedLine {
    was: bool,
    told: u32,
    line: Option<Message>,
    left: f32,
}

impl BustedLine {
    pub fn observe(&mut self, busted: bool, dt: f32) {
        if dt.is_finite() && dt > 0.0 {
            self.left = (self.left - dt).max(0.0);
        }
        if self.left <= 0.0 {
            self.line = None;
        }
        let was = std::mem::replace(&mut self.was, busted);
        if was || !busted {
            return;
        }
        let text = crate::i18n::game(LABEL).unwrap_or_else(|| "BUSTED".to_owned());
        let serial = SERIAL_BASE.wrapping_add(self.told);
        self.told = self.told.wrapping_add(1);
        self.line = Some(Message { serial, text, kind: MessageKind::Busted });
        self.left = LINE_SECS;
    }

    pub fn message(&self) -> Option<&Message> {
        self.line.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_plays_once_for_each_bust() {
        let mut line = BustedLine::default();
        line.observe(false, 0.1);
        assert!(line.message().is_none());
        line.observe(true, 0.1);
        let first = line.message().expect("the bust is told").serial;
        line.observe(true, LINE_SECS + 0.1);
        assert!(line.message().is_none(), "gone when its script has played, though the player is still busted");
        line.observe(false, 0.1);
        line.observe(true, 0.1);
        assert_ne!(line.message().map(|m| m.serial), Some(first), "the next bust plays it again");
    }
}

//! The lines the HUD says while a race runs (`docs/specs/race-mode.md` section 9): the time of a finished lap, and in a
//! tollbooth race the time a tollbooth adds, the time left to the next one and the last ten seconds. A plain checkpoint
//! has no line.

use blackbox_race::Race;
use nfsmw_data::gameplay::RaceType;

use super::flow::flash;
use super::{Banner, RaceSession};
use crate::hud::{Message, MessageKind, game_word, short_time};

const LABEL_LAP_TIME: u32 = 0x7A6F_9F0A;
const LABEL_TIME_BONUS: u32 = 0x1C07_4E14;
const LABEL_NEXT_TOLLBOOTH: u32 = 0x1714_71B4;
const LABEL_HURRY: u32 = 0x862A_0519;
/// Seconds a lap's time stays: the length of its script.
const LAP_SECS: f32 = 2.4;
/// Seconds the time bonus stays, and after it the time left to the next tollbooth.
const BONUS_SECS: f32 = 2.0;
const NEXT_SECS: f32 = 2.0;
/// The time left at which the clock's own line comes up, and at which it gets urgent.
const HURRY_AT: f32 = 10.0;
const LAST_AT: f32 = 5.0;
/// The serial of the hurry line: past any banner's, under the race-over line's.
const HURRY_SERIAL: u32 = (1 << 30) - 1;

/// The line about the next tollbooth, which follows a time bonus.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct NextToll {
    /// Seconds until it is gone, the bonus before it included.
    left: f32,
    /// The bonus's serial: it goes on in the same line.
    serial: u32,
}

impl NextToll {
    pub fn advance(&mut self, dt: f32) {
        self.left = (self.left - dt).max(0.0);
    }
}

/// The player finished a lap in `secs`. A line that is up stays.
pub(super) fn lap(session: &mut RaceSession, secs: f32) {
    if session.banner.left <= 0.0 {
        timed(&mut session.banner, (LABEL_LAP_TIME, "LAP TIME"), &short_time(secs), LAP_SECS);
    }
}

/// A tollbooth added `secs` to the player's clock.
pub(super) fn bonus(session: &mut RaceSession, secs: f32) {
    timed(&mut session.banner, (LABEL_TIME_BONUS, "TIME BONUS!"), &format!("+{}", short_time(secs)), BONUS_SECS);
    session.next_toll = NextToll { left: BONUS_SECS + NEXT_SECS, serial: session.banner.serial };
}

fn timed(banner: &mut Banner, (label, english): (u32, &str), time: &str, secs: f32) {
    flash(banner, format!("{}\n{time}", game_word(label, english)), secs);
    banner.kind = MessageKind::Timed;
}

/// The line the clock of a tollbooth race says now: over any other in the last ten seconds, and `None` while the
/// player has time and has just passed no tollbooth.
pub(super) fn clock(session: &RaceSession, engine: &Race) -> Option<Message> {
    let running = session.kind == RaceType::Tollbooth && engine.has_time_limit() && session.result.is_none();
    running.then(|| line(engine.time_left(), session.banner.left > 0.0, session.next_toll)).flatten()
}

fn line(left: f32, bannered: bool, next: NextToll) -> Option<Message> {
    if left > 0.0 && left <= HURRY_AT {
        let text = format!("{}!\n{}", game_word(LABEL_HURRY, "HURRY"), short_time(left));
        return Some(Message::of(HURRY_SERIAL, text, MessageKind::Hurry { last: left <= LAST_AT }));
    }
    if left <= 0.0 || bannered || next.left <= 0.0 {
        return None;
    }
    let text = format!("{}\n{}", game_word(LABEL_NEXT_TOLLBOOTH, "NEXT TOLLBOOTH"), short_time(left));
    Some(Message::of(next.serial, text, MessageKind::Timed))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEXT: NextToll = NextToll { left: 1.5, serial: 7 };

    fn text(message: Option<Message>) -> String {
        message.map_or_else(String::new, |message| message.text)
    }

    #[test]
    fn the_next_tollbooth_follows_the_bonus_in_the_same_line() {
        assert_eq!(line(42.5, true, NEXT), None, "the bonus is still up");
        let shown = line(42.5, false, NEXT).unwrap();
        assert_eq!((shown.serial, shown.kind), (7, MessageKind::Timed));
        assert!(shown.text.ends_with("\n42.50"));
        assert_eq!(line(42.5, false, NextToll::default()), None);
    }

    #[test]
    fn the_last_ten_seconds_hurry_the_player_over_any_other_line() {
        let hurry = |left| line(left, true, NEXT).map(|message| message.kind);
        assert_eq!(hurry(10.1), None);
        assert_eq!(hurry(10.0), Some(MessageKind::Hurry { last: false }));
        assert_eq!(hurry(5.0), Some(MessageKind::Hurry { last: true }));
        assert_eq!(hurry(0.0), None, "the race is over");
        assert!(text(line(9.25, true, NEXT)).ends_with("!\n 9.25"));
    }

    #[test]
    fn the_next_toll_runs_out() {
        let mut next = NEXT;
        next.advance(1.0);
        assert_eq!(next.left, 0.5);
        next.advance(1.0);
        assert_eq!(next.left, 0.0);
    }
}

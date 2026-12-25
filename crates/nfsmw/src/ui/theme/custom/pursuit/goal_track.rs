//! What the milestone rows of the pursuit panel remember from frame to frame (`docs/specs/custom-hud/pursuit.md` section
//! 2.1): which milestone's progress is in the light, when a value rose and when a milestone was reached.
//!
//! The rules are the original's board's (`hud/milestone_board.rs`): the light moves on to the next open milestone every
//! [`EACH`] seconds, and a value that rises brings its milestone forward at once and flashes it. Two things are ours. A
//! value that never rests (the bounty climbs all the time) comes forward on its first rise only, so it cannot hide the
//! others. A milestone that is reached keeps the light for [`REACHED_SECS`].

use crate::hud::{BoardSlot, MILESTONE_SLOTS, MilestoneBoard, MilestoneDisplay};

/// Seconds the light stays with an open milestone, and with one just reached.
pub const EACH: f32 = 3.0;
pub const REACHED_SECS: f32 = 3.0;
/// A rise this soon after the one before is a value on the move, not news.
const STEADY: f32 = 1.5;

/// One milestone of the board, as last seen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    value: f32,
    goal: f32,
    done: bool,
    /// When the value last rose.
    rose: Option<f32>,
    /// The last rise that was news: when, and the value before it.
    news: Option<(f32, f32)>,
    /// When it was reached in this chase.
    reached: Option<f32>,
}

impl Seen {
    fn first(slot: &BoardSlot) -> Self {
        Self { value: slot.value, goal: slot.goal, done: slot.done, rose: None, news: None, reached: None }
    }
}

/// The memory of the board, moved on once a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Goals {
    seen: [Option<Seen>; MILESTONE_SLOTS],
    lit: Option<usize>,
    /// When the light came to `lit`.
    since: f32,
}

impl Goals {
    /// Moves on to the board of the frame at `now`. No board forgets everything.
    pub fn update(&mut self, board: Option<&MilestoneBoard>, now: f32) {
        let slots = board.map_or(&[][..], |board| &board.slots[..board.slots.len().min(MILESTONE_SLOTS)]);
        if slots.is_empty() {
            *self = Self::default();
            return;
        }
        for (i, seen) in self.seen.iter_mut().enumerate() {
            let Some(slot) = slots.get(i) else {
                *seen = None;
                continue;
            };
            let before = seen.filter(|before| before.goal == slot.goal);
            *seen = Some(before.map_or_else(|| Seen::first(slot), |before| moved(before, slot, now)));
        }
        self.move_light(slots, now);
    }

    fn move_light(&mut self, slots: &[BoardSlot], now: f32) {
        let is_now = |at: Option<f32>| at == Some(now);
        let find = |test: &dyn Fn(&Seen) -> bool| self.seen.iter().rposition(|seen| seen.as_ref().is_some_and(test));
        if let Some(i) = find(&|seen| is_now(seen.reached)) {
            (self.lit, self.since) = (Some(i), now);
            return;
        }
        let celebrating = self.lit.and_then(|i| self.reached_age(i, now)).is_some_and(|age| age < REACHED_SECS);
        if celebrating {
            return;
        }
        if let Some(i) = find(&|seen| is_now(seen.news.map(|(at, _)| at))) {
            (self.lit, self.since) = (Some(i), now);
            return;
        }
        let open = |i: usize| slots.get(i).is_some_and(|slot| !slot.done);
        if self.lit.is_some_and(open) && now - self.since < EACH {
            return;
        }
        let from = self.lit.map_or(0, |i| i + 1);
        let next = (0..slots.len()).map(|step| (from + step) % slots.len()).find(|&i| open(i));
        if next != self.lit {
            self.since = now;
        }
        self.lit = next;
    }

    /// The slot in the light and how long it has been; `None` once every milestone is done.
    pub fn lit(&self, now: f32) -> Option<(usize, f32)> {
        self.lit.map(|i| (i, (now - self.since).max(0.0)))
    }

    /// Seconds since slot `i` was reached, when that was in this chase.
    pub fn reached_age(&self, i: usize, now: f32) -> Option<f32> {
        let at = self.seen.get(i).copied().flatten()?.reached?;
        Some((now - at).max(0.0))
    }

    /// Seconds since a rise of slot `i` was news, and the value before it.
    pub fn news(&self, i: usize, now: f32) -> Option<(f32, f32)> {
        let (at, before) = self.seen.get(i).copied().flatten()?.news?;
        Some(((now - at).max(0.0), before))
    }
}

/// `before` as the frame at `now` has it.
fn moved(before: Seen, slot: &BoardSlot, now: f32) -> Seen {
    let rises = slot.value > before.value && !slot.done && slot.display != MilestoneDisplay::Time;
    let news = rises && before.rose.is_none_or(|at| now - at >= STEADY);
    Seen {
        value: slot.value,
        goal: slot.goal,
        done: slot.done,
        rose: if rises { Some(now) } else { before.rose },
        news: if news { Some((now, before.value)) } else { before.news },
        reached: match (before.done, slot.done) {
            (false, true) => Some(now),
            (true, true) => before.reached,
            (_, false) => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(value: f32, goal: f32) -> BoardSlot {
        let done = value >= goal;
        BoardSlot { icon: 1, label: None, display: MilestoneDisplay::Number, value, goal, done }
    }

    /// The slot in the light after each `(now, values)`, every milestone asking for its slot's goal.
    fn lights(goals: &mut Goals, frames: &[(f32, &[f32])]) -> Vec<Option<usize>> {
        let light = |&(now, values): &(f32, &[f32])| {
            let slots = values.iter().enumerate().map(|(i, &value)| slot(value, 10.0 * (i + 1) as f32)).collect();
            goals.update(Some(&MilestoneBoard { slots }), now);
            goals.lit(now).map(|(i, _)| i)
        };
        frames.iter().map(light).collect()
    }

    #[test]
    fn the_light_goes_round_the_open_milestones() {
        let still: &[f32] = &[3.0, 20.0, 3.0];
        let frames = [(0.0, still), (2.9, still), (3.0, still), (6.1, still)];
        assert_eq!(lights(&mut Goals::default(), &frames), [Some(0), Some(0), Some(2), Some(0)]);
        let all_done: &[f32] = &[10.0];
        assert_eq!(
            lights(&mut Goals::default(), &[(0.0, all_done)]),
            [None],
            "done before the chase: no moment for it"
        );
    }

    #[test]
    fn a_rise_brings_its_milestone_forward_at_once_and_starts_its_time_again() {
        let mut goals = Goals::default();
        let frames: [(f32, &[f32]); 4] =
            [(0.0, &[1.0, 1.0]), (1.0, &[1.0, 2.0]), (3.9, &[1.0, 2.0]), (4.0, &[1.0, 2.0])];
        assert_eq!(lights(&mut goals, &frames), [Some(0), Some(1), Some(1), Some(0)]);
        assert_eq!(goals.news(1, 4.0), Some((3.0, 1.0)));
        assert_eq!(goals.news(0, 4.0), None);
    }

    #[test]
    fn a_value_that_never_rests_does_not_hide_the_others() {
        let mut goals = Goals::default();
        let frames: [(f32, &[f32]); 5] =
            [(0.0, &[1.0, 1.0]), (1.0, &[2.0, 1.0]), (1.5, &[3.0, 2.0]), (2.0, &[4.0, 2.0]), (2.5, &[5.0, 2.0])];
        assert_eq!(lights(&mut goals, &frames), [Some(0), Some(0), Some(1), Some(1), Some(1)]);
    }

    #[test]
    fn a_reached_milestone_keeps_the_light_for_its_moment() {
        let mut goals = Goals::default();
        let frames: [(f32, &[f32]); 5] =
            [(0.0, &[9.0, 1.0]), (1.0, &[10.0, 1.0]), (2.0, &[10.0, 2.0]), (3.9, &[10.0, 2.0]), (4.1, &[10.0, 2.0])];
        assert_eq!(lights(&mut goals, &frames), [Some(0), Some(0), Some(0), Some(0), Some(1)]);
        assert!(goals.reached_age(0, 4.0).is_some_and(|age| (age - 3.0).abs() < 1e-5));
        assert_eq!(goals.reached_age(1, 4.0), None);
    }

    #[test]
    fn a_new_chase_is_no_news() {
        let mut goals = Goals::default();
        lights(&mut goals, &[(0.0, &[5.0, 5.0]), (1.0, &[0.0, 0.0])]);
        assert_eq!((goals.news(0, 1.0), goals.news(1, 1.0)), (None, None), "a value that falls did not rise");
        goals.update(None, 2.0);
        assert_eq!(goals, Goals::default());
    }

    #[test]
    fn a_time_runs_without_coming_forward() {
        let time = |value| BoardSlot { display: MilestoneDisplay::Time, ..slot(value, 100.0) };
        let mut goals = Goals::default();
        for (now, value) in [(0.0, 1.0), (1.0, 2.0)] {
            goals.update(Some(&MilestoneBoard { slots: vec![slot(1.0, 5.0), time(value)] }), now);
        }
        assert_eq!(goals.lit(1.0), Some((0, 1.0)));
    }
}

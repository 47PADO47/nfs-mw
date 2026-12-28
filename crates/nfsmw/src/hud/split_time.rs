//! The original's Split Time line: the gap to the leader, or of the leader to the second car, at fixed shares of the
//! race. Spec: `docs/specs/split-time.md`.

use std::collections::BTreeMap;

use nfsmw_data::gameplay::RaceType;

use super::leaders::ROWS;

/// The percent of a lap between two split points of a race of `kind`; `None` for a race without them.
fn spacing(kind: RaceType) -> Option<i32> {
    match kind {
        RaceType::Sprint | RaceType::Tollbooth => Some(25),
        RaceType::Circuit | RaceType::Knockout => Some(50),
        _ => None,
    }
}

/// The running race as the split points read it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment<'a> {
    pub kind: RaceType,
    pub laps: u32,
    /// The race clock, seconds. A tollbooth race's runs down.
    pub clock: f32,
    /// Percent of the whole race done, by leaderboard row.
    pub percent: &'a [f32],
    /// The player's row.
    pub player: usize,
}

/// A gap to show.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Split {
    /// The player leads, so the gap is the second car's.
    pub ahead: bool,
    pub seconds: f32,
}

/// The times at which the rows of the leaderboard passed the split points of one race.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SplitTimer {
    percent: [i32; ROWS],
    passed: BTreeMap<(usize, i32), f32>,
}

impl SplitTimer {
    /// Takes the frame's standing. Returns the gap when this frame completes one.
    pub fn step(&mut self, now: Moment) -> Option<Split> {
        let spacing = spacing(now.kind)?;
        // The leader waits for the second car, anyone else for themselves.
        let awaited = now.player.max(1);
        let mut split = None;
        for (row, &percent) in now.percent.iter().take(ROWS).enumerate() {
            let at = (percent * now.laps.max(1) as f32) as i32;
            let before = std::mem::replace(&mut self.percent[row], at);
            let on_point = at > before && at % spacing == 0 && percent > 0.0 && percent < 100.0;
            if !on_point || self.passed.contains_key(&(row, at)) {
                continue;
            }
            self.passed.insert((row, at), now.clock);
            if row != awaited {
                continue;
            }
            split = self
                .passed
                .get(&(0, at))
                .map(|leader| Split { ahead: now.player == 0, seconds: (now.clock - leader).abs() });
        }
        split
    }
}

impl Split {
    /// The line: the caption, and the gap with its sign under it.
    pub fn text(self, caption: &str) -> String {
        let sign = match self.ahead {
            true => '+',
            false => '-',
        };
        format!("{caption}\n{sign}{}", time(self.seconds))
    }
}

/// A short time as the original writes it in a line: `0.42`, ` 1.42`, ` 1:02.34`.
pub fn time(seconds: f32) -> String {
    let hundredths = (seconds.max(0.0) * 100.0) as u64;
    let (whole, rest) = (hundredths / 100, hundredths % 100);
    match whole {
        0 => format!("0.{rest:02}"),
        1..60 => format!("{whole:2}.{rest:02}"),
        _ => format!("{:2}:{:02}.{rest:02}", whole / 60, whole % 60),
    }
}

#[cfg(test)]
#[path = "split_time_tests.rs"]
mod tests;

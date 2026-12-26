//! What the signals of a survey came to: a turn, a change of lane or nothing.

use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

/// A heading change (radians) to the signalled side that counts as the turn, and one that shows it has begun.
const TURNED: f32 = 0.26;
const BEGUN: f32 = 0.07;
/// Metres to the signalled side along the road that count as a change of lane.
const MOVED: f32 = 1.8;
/// Steps across the road between two rows that are larger than this (metres) come from another middle line.
const JUMP: f32 = 0.8;
/// How long after a signal (seconds) its turn may still come.
const GRACE: f32 = 3.0;

struct Row {
    time: f32,
    /// Radians, growing to the right.
    heading: f32,
    across: f32,
    /// 1 to the right, -1 to the left, 0 without a signal.
    side: f32,
}

#[derive(Debug, Default)]
pub struct Verdict {
    /// Signals that began and ended inside the recording, and the seconds they lasted.
    pub signals: usize,
    pub seconds: f32,
    /// Those of them that came to nothing.
    pub wrong: usize,
    pub wrong_seconds: f32,
    /// Seconds from the signal to the start of its turn, and from the end of the turn to the end of the signal.
    pub before: Vec<f32>,
    pub after: Vec<f32>,
}

/// The value below which `share` of `values` lie.
pub fn percentile(values: &[f32], share: f32) -> f32 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    sorted[((sorted.len() - 1) as f32 * share).round() as usize]
}

impl Verdict {
    /// Reads the rows [`record`](super::record) wrote.
    pub fn of(recording: &str) -> Self {
        let mut cars: BTreeMap<(&str, &str), Vec<Row>> = BTreeMap::new();
        for line in recording.lines() {
            let cells: Vec<&str> = line.split(',').collect();
            let number = |i: usize| cells[i].parse::<f32>().unwrap();
            let rows = cars.entry((cells[0], cells[2])).or_default();
            let mut heading = number(5).atan2(number(6));
            if let Some(last) = rows.last() {
                heading = last.heading + (heading - last.heading + PI).rem_euclid(TAU) - PI;
            }
            let side = match cells[17] {
                side if side.contains("Right") => 1.0,
                side if side.contains("Left") => -1.0,
                _ => 0.0,
            };
            rows.push(Row { time: number(1), heading, across: number(23), side });
        }
        let mut verdict = Self::default();
        cars.values().for_each(|rows| verdict.judge(rows));
        verdict
    }

    fn judge(&mut self, rows: &[Row]) {
        let mut from = 0;
        while from < rows.len() {
            let side = rows[from].side;
            let to = from + rows[from..].iter().take_while(|row| row.side == side).count();
            // One that is cut off by the recording cannot be judged.
            if side != 0.0 && from > 0 && to < rows.len() {
                self.judge_signal(rows, from, to - 1);
            }
            from = to;
        }
    }

    fn judge_signal(&mut self, rows: &[Row], from: usize, to: usize) {
        let (first, last) = (&rows[from], &rows[to]);
        let seconds = last.time - first.time;
        self.signals += 1;
        self.seconds += seconds;
        let window: Vec<&Row> = rows[from..].iter().take_while(|row| row.time < last.time + GRACE).collect();
        let turned = |row: &Row| (row.heading - first.heading) * first.side;
        let most = window.iter().map(|row| turned(row)).fold(0.0, f32::max);
        if most > TURNED {
            let begins = window.iter().find(|row| turned(row) > BEGUN).unwrap().time;
            let ends = window.iter().find(|row| turned(row) > most * 0.92).unwrap().time;
            self.before.push(begins - first.time);
            self.after.push(last.time - ends);
            return;
        }
        let steps = window.windows(2).map(|two| two[1].across - two[0].across).filter(|step| step.abs() < JUMP);
        let mut across = 0.0;
        let moved = steps.fold(0.0_f32, |most, step| {
            across += step * first.side;
            most.max(across)
        });
        if moved < MOVED {
            self.wrong += 1;
            self.wrong_seconds += seconds;
        }
    }
}

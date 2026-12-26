//! The beat a results page is counted out on **[ours]** (`docs/specs/custom-hud/menus.md`, "Counting out"): its rows land one
//! by one, what each paid runs into the figure over them, and the figure is hit once when all of it is in. The screen's
//! logic keeps the time, asks for the original's sounds on the beats and lets a press end it; a look only draws how old
//! each part is.

/// When the first row lands, seconds after the page is up, and how long the next one waits for it.
const FIRST: f32 = 0.28;
const STEP: f32 = 0.34;
/// The longer wait after a row that is an achievement of its own.
const MOMENT: f32 = 0.20;
/// The longest the rows may take together: many of them land faster.
const ROWS_MOST: f32 = 1.8;
/// How long an amount runs into the figure, and how long after the last row the figure is hit.
const RUN: f32 = 0.24;
const REST: f32 = 0.42;

/// Longer than anything on the page moves after its beat.
const SETTLED: f32 = 10.0;

/// What happens on a beat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beat {
    /// The row lands.
    Row(usize),
    /// All of it is in.
    Total,
}

/// A results page being counted out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tally {
    /// When each row lands, and when the figure is hit.
    lands: Vec<f32>,
    total: f32,
    now: f32,
    /// How many beats have been handed out.
    beats: usize,
}

impl Tally {
    /// The tally of the rows, each `true` when it is an achievement of its own.
    pub fn new(rows: impl IntoIterator<Item = bool>) -> Self {
        let mut at = 0.0;
        let mut lands = Vec::new();
        let mut last = 0.0;
        for moment in rows {
            lands.push(at);
            last = at;
            at += STEP + if moment { MOMENT } else { 0.0 };
        }
        let squeeze = (ROWS_MOST / last.max(ROWS_MOST)).min(1.0);
        let lands: Vec<f32> = lands.into_iter().map(|at| FIRST + at * squeeze).collect();
        let total = lands.last().copied().unwrap_or(0.0) + REST;
        Self { lands, total, now: 0.0, beats: 0 }
    }

    /// Goes on by `dt` seconds and returns the beats that were passed. After the last one it still has to go on, for what
    /// the look moves from there.
    pub fn advance(&mut self, dt: f32) -> Vec<Beat> {
        self.now += dt.max(0.0);
        let mut passed = Vec::new();
        while self.beats <= self.lands.len() {
            let row = self.lands.get(self.beats);
            if self.now < row.copied().unwrap_or(self.total) {
                break;
            }
            passed.push(match row {
                Some(_) => Beat::Row(self.beats),
                None => Beat::Total,
            });
            self.beats += 1;
        }
        passed
    }

    /// Ends the count at once; `false` when it had ended. What was not up yet lands together, on the last beat.
    pub fn finish(&mut self) -> bool {
        if self.done() {
            return false;
        }
        for land in &mut self.lands {
            *land = land.min(self.now);
        }
        (self.total, self.beats) = (self.now, self.lands.len() + 1);
        true
    }

    /// Ends the count long ago: everything stands, and nothing is still falling into its place.
    pub fn settle(&mut self) {
        self.finish();
        self.now += SETTLED;
    }

    pub fn done(&self) -> bool {
        self.beats > self.lands.len()
    }

    /// How long ago row `i` landed; below 0 before it does.
    pub fn row_age(&self, i: usize) -> f32 {
        self.lands.get(i).map_or(f32::MAX, |land| self.now - land)
    }

    /// How long ago the last row that is up landed; no time at all ago means it lands now, and a long one that none is up.
    pub fn last_landed(&self) -> f32 {
        self.lands.iter().map(|land| self.now - land).filter(|age| *age >= 0.0).fold(f32::MAX, f32::min)
    }

    /// How long ago the figure was hit; below 0 before it is.
    pub fn total_age(&self) -> f32 {
        self.now - self.total
    }

    /// The figure now: what the rows that have landed paid, the last of it still running in.
    pub fn counted(&self, paid: impl IntoIterator<Item = u32>) -> u32 {
        let whole = self.done();
        let sum = paid.into_iter().enumerate().fold(0.0, |sum, (i, paid)| {
            let share = match whole {
                true => 1.0,
                false => (self.row_age(i) / RUN).clamp(0.0, 1.0),
            };
            sum + f64::from(paid) * f64::from(share)
        });
        sum.round().min(f64::from(u32::MAX)) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn ran(tally: &mut Tally, secs: f32) -> Vec<Beat> {
        (0..(secs / FRAME).round() as usize).flat_map(|_| tally.advance(FRAME)).collect()
    }

    #[test]
    fn the_rows_land_one_by_one_and_the_figure_is_hit_last() {
        let mut tally = Tally::new([false, false, true]);
        assert_eq!(ran(&mut tally, 0.2), []);
        assert!(tally.row_age(0) < 0.0);
        assert_eq!(ran(&mut tally, 0.2), [Beat::Row(0)]);
        assert!(tally.row_age(0) > 0.0 && tally.row_age(1) < 0.0);
        assert_eq!(ran(&mut tally, 2.0), [Beat::Row(1), Beat::Row(2), Beat::Total]);
        assert!(tally.done() && tally.total_age() > 0.0);
        assert_eq!(ran(&mut tally, 5.0), [], "once");
    }

    #[test]
    fn a_long_list_takes_no_longer_than_a_page_may() {
        for rows in 0..12 {
            let mut tally = Tally::new(vec![true; rows]);
            let beats = ran(&mut tally, 2.6);
            assert_eq!((beats.len(), tally.done()), (rows + 1, true), "{rows} rows");
        }
    }

    #[test]
    fn a_press_puts_everything_there_once() {
        let mut tally = Tally::new([false, true]);
        ran(&mut tally, 0.3);
        assert!(tally.finish());
        assert!(tally.done() && tally.row_age(1) >= 0.0 && tally.total_age() >= 0.0);
        assert_eq!(tally.counted([2_500, 5_000]), 7_500);
        assert!(!tally.finish(), "the second press goes on");
        assert_eq!(ran(&mut tally, 3.0), []);
        assert!(tally.total_age() > 2.9, "what the look moves after the hit still runs");
        let mut still = Tally::new([false, true]);
        still.settle();
        assert!(still.done() && still.row_age(1) >= SETTLED && still.total_age() >= SETTLED);
    }

    #[test]
    fn the_figure_only_grows_and_ends_on_the_sum() {
        let mut tally = Tally::new([false; 3]);
        let paid = [2_500, 0, 5_000];
        let mut last = 0;
        while !tally.done() {
            tally.advance(FRAME);
            let now = tally.counted(paid);
            assert!(now >= last && now <= 7_500);
            last = now;
        }
        assert_eq!(last, 7_500);
        assert_eq!(tally.counted([u32::MAX, u32::MAX]), u32::MAX);
    }
}

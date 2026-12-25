//! An engine that breaks down on a timer: it stumbles for a while, then gives out
//! (`docs/specs/engine-sabotage.md`).

use super::Powertrain;

/// How far the engine speed swings each step while the engine stumbles, as a fraction of itself.
const SWING: f32 = 0.5;
/// How fast the swing turns (rad per second of the time left): twelve turns a second.
const SWING_RATE: f32 = 12.0 * std::f32::consts::TAU;

/// The state of an engine that was sabotaged.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Failure {
    #[default]
    None,
    /// Stumbling, with this many seconds left.
    Stumbling(f32),
    /// Given out: no throttle and no nitrous until it is repaired.
    Failed,
}

impl Powertrain {
    /// The engine stumbles for `secs` seconds and then gives out. The pedal keeps working until it does. An engine that
    /// is already failing keeps its first timer.
    pub fn sabotage_engine(&mut self, secs: f32) {
        if self.failure == Failure::None && secs > 0.0 {
            self.failure = Failure::Stumbling(secs);
        }
    }

    /// The engine runs as it should again.
    pub fn repair_engine(&mut self) {
        self.failure = Failure::None;
    }

    /// Whether a sabotaged engine has given out.
    pub fn engine_failed(&self) -> bool {
        self.failure == Failure::Failed
    }

    /// Counts the failure down and swings the engine speed. The torque loop calls it before the engine speed is
    /// integrated and limited.
    pub(in crate::drivetrain) fn stumble(&mut self, dt: f32) {
        let Failure::Stumbling(left) = self.failure else { return };
        let left = left - dt;
        if left <= 0.0 {
            self.failure = Failure::Failed;
            return;
        }
        self.failure = Failure::Stumbling(left);
        self.omega *= 1.0 + SWING * (left * SWING_RATE).sin();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drivetrain::tests::{engine, trans};
    use crate::induction::InductionSpec;
    use crate::nos::NosSpec;

    const DT: f32 = 1.0 / 120.0;

    fn running() -> Powertrain {
        let mut p = Powertrain::new(engine(), trans(), InductionSpec::default(), NosSpec::default(), 0.33);
        p.omega = 400.0;
        p
    }

    #[test]
    fn a_sabotaged_engine_swings_for_its_time_and_then_gives_out() {
        let mut p = running();
        p.sabotage_engine(5.0);
        let (mut lowest, mut highest) = (f32::MAX, f32::MIN);
        for _ in 0..590 {
            p.omega = 400.0;
            p.stumble(DT);
            lowest = lowest.min(p.omega);
            highest = highest.max(p.omega);
        }
        assert!(!p.engine_failed(), "it still runs just before the time is over");
        assert!(lowest < 210.0 && highest > 590.0, "the speed swings by about half: {lowest} to {highest}");
        for _ in 0..20 {
            p.stumble(DT);
        }
        assert!(p.engine_failed());
        p.repair_engine();
        assert!(!p.engine_failed());
    }

    #[test]
    fn an_engine_nobody_touched_is_left_alone() {
        let mut p = running();
        p.stumble(DT);
        assert_eq!(p.omega, 400.0);
        assert!(!p.engine_failed());
    }

    #[test]
    fn a_second_sabotage_does_not_restart_the_timer() {
        let mut p = running();
        p.sabotage_engine(0.1);
        p.stumble(0.05);
        p.sabotage_engine(5.0);
        p.stumble(0.06);
        assert!(p.engine_failed());
    }
}

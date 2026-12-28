//! Per-unit pursuit sight on the car's own AI task. Spec: ai-pursuit-visibility-clocks.md.

use blackbox_pursuit::sight::{SightClock, TEST_PERIOD};

use super::AiCar;
#[cfg(test)]
use crate::scenes::world::ai::cop::THINK_PERIOD;

#[derive(Debug, Clone)]
pub(super) struct Sight {
    active: bool,
    pending: std::collections::VecDeque<f32>,
    clock: SightClock,
}

impl Default for Sight {
    fn default() -> Self {
        Self { active: true, pending: Default::default(), clock: SightClock::default() }
    }
}

impl Sight {
    pub(super) fn without_target(&mut self) {
        self.pending.clear();
        self.clock.test_timer = TEST_PERIOD;
        self.clock.since_seen = TEST_PERIOD;
    }

    /// Back from collision suspension: test at the next task, but bring no sighting into the pursuit. The 0.25 s of a
    /// unit without a target is below the pursuit's seven-second grace and would re-acquire an unseen player.
    fn reactivate(&mut self) {
        self.pending.clear();
        self.clock.test_timer = TEST_PERIOD;
        self.clock.since_seen = self.clock.since_seen.max(SightClock::default().since_seen);
    }

    pub(super) fn hash_into(&self, hash: &mut crate::scenes::world::StateHasher) {
        hash.u32(self.pending.len() as u32);
        for &dt in &self.pending {
            hash.f32(dt);
        }
        hash.bool(self.active);
        hash.f32(self.clock.test_timer);
        hash.f32(self.clock.since_seen);
    }
}

impl AiCar {
    /// Original aggregation excludes inactive vehicles. Collision suspension is the world's activity boundary.
    pub(in crate::scenes::world::ai) fn set_sight_active(&mut self, active: bool) {
        if !self.sight.active && active {
            self.sight.reactivate();
        }
        self.sight.active = active;
        if !active {
            self.sight.pending.clear();
        }
    }

    pub(in crate::scenes::world::ai) fn sight_active(&self) -> bool {
        self.sight.active
    }

    /// Chase sight accumulates time. A patrol needs just one search at the next sensing pass.
    pub(in crate::scenes::world::ai) fn queue_sight_task(&mut self) {
        if self.is_patrol() && !self.sight.pending.is_empty() {
            return;
        }
        self.sight.pending.push_back(self.think_delta);
    }

    pub(in crate::scenes::world::ai) fn sight_task_pending(&self) -> bool {
        !self.sight.pending.is_empty()
    }

    /// Resolve queued tasks once. `None` means no task was pending; `Some` says whether its ray is due.
    pub(in crate::scenes::world::ai) fn next_sight_task(&mut self) -> Option<bool> {
        let dt = self.sight.pending.pop_front()?;
        Some(self.sight.clock.advance(dt))
    }

    pub(in crate::scenes::world::ai) fn forget_sight_target(&mut self) {
        self.sight.without_target();
    }

    pub(in crate::scenes::world::ai) fn sight_age(&self) -> f32 {
        self.sight.clock.since_seen
    }

    pub(super) fn saw_target(&mut self) {
        self.sight.clock.saw_target();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn with_age(since_seen: f32) -> Sight {
        Sight { clock: SightClock { since_seen, ..Default::default() }, ..Default::default() }
    }

    #[test]
    fn sight_clocks_use_each_tasks_scaled_elapsed_time() {
        let mut sight = with_age(-0.25);
        for _ in 0..7 {
            assert!(!sight.clock.advance(1.0 / 30.0));
        }
        assert!(sight.clock.advance(1.0 / 30.0));
        assert!((sight.clock.since_seen - 1.0 / 60.0).abs() < 1e-6);
        assert!((sight.clock.test_timer - 1.0 / 60.0).abs() < 1e-6);
    }

    #[test]
    fn constructor_and_promoted_patrol_have_distinct_initial_test_phases() {
        let mut spawned = Sight::default();
        assert!(!spawned.clock.advance(THINK_PERIOD));
        assert!(spawned.clock.advance(THINK_PERIOD));
        let mut promoted = Sight::default();
        promoted.without_target();
        assert!(promoted.clock.advance(THINK_PERIOD));
    }

    #[test]
    fn a_failed_query_does_not_clear_recent_sight_until_its_timer_advances_past_zero() {
        let mut sight = with_age(-0.25);
        sight.clock.advance(THINK_PERIOD);
        assert!(sight.clock.since_seen <= 0.0);
        sight.clock.advance(THINK_PERIOD);
        assert!(sight.clock.since_seen > 0.0);
    }

    #[test]
    fn reactivation_tests_at_the_next_task_without_a_sighting() {
        let grace = blackbox_pursuit::cooldown::TUNING.grace;
        let mut resumed = with_age(3.0);
        resumed.reactivate();
        assert!(resumed.clock.since_seen > grace, "a resumed unit must not re-acquire the pursuit");
        assert!(resumed.clock.advance(THINK_PERIOD), "it tests at its next task");
        let mut long_lost = with_age(140.0);
        long_lost.reactivate();
        assert_eq!(long_lost.clock.since_seen, 140.0, "an older age is kept");
    }

    #[test]
    fn fractional_task_remainder_is_retained_across_visibility_queries() {
        let mut sight = Sight::default();
        let tests = (0..30).filter(|_| sight.clock.advance(THINK_PERIOD)).count();
        assert_eq!(tests, 16);
        assert!(sight.clock.test_timer >= 0.0 && sight.clock.test_timer < 0.25);
    }
}

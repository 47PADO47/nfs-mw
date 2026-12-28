//! Counts what the road probe finds, for the checks on installed races.

use blackbox_collision::CollisionWorld;

use crate::scenes::world::ai::population_stats::Rejection;
use crate::scenes::world::ai::{Focus, TrafficWorld};

impl TrafficWorld {
    /// Probes the road `count` times from `focus`: the probes that found a traffic lane, and how many of those the race's
    /// roads refused.
    pub(in crate::scenes::world) fn count_probes(
        &mut self,
        focus: Focus,
        count: u32,
        collision: &CollisionWorld,
    ) -> (u64, u64) {
        let seen = |world: &Self| {
            let stats = &world.population_stats;
            (stats.attempts - stats.rejected[Rejection::Lane as usize], stats.rejected[Rejection::Route as usize])
        };
        let before = seen(self);
        for _ in 0..count {
            let _ = self.find_site(false, focus, collision);
        }
        let after = seen(self);
        (after.0 - before.0, after.1 - before.1)
    }
}

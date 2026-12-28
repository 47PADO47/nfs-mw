//! The support roll of a chase (spec `ai-pursuit-formations.md` section 6): the check every `SUPPORT_CHECK` seconds after the
//! level's minimum delay, while the cops see the player. The priority check of the leader options runs once per heat, then
//! the base roll of the heavy and leader options. A heavy roadblock is recorded for the world to place; a ram or leader
//! request waits for the chase to take it ([`Police::take_support_request`]). Child of `police`.

use blackbox_pursuit::support::{Option_, Request, Strategy};

use super::{Police, SUPPORT_CHECK};

impl Police {
    pub(in crate::scenes::world::ai) fn support_status(&self, level: u32) -> String {
        format!(
            "support {:.1}/{:.1} s, next check {:.1} s, seen={}, busy={}, attached roadblock={}, heavy active {:.1} s; heli gate: {}",
            self.pursuit_time,
            self.support_minimum_delay(level),
            self.support_timer.max(0.0),
            self.is_perp_in_sight(),
            self.support_busy() || self.support_requested.is_some(),
            self.roadblock_standing,
            self.roadblock.active_secs.max(0.0),
            self.heli_blocker(level).unwrap_or("eligible"),
        )
    }

    /// The support check: while the player is seen, every elapsed check interval, after the minimum delay, the roll of
    /// this check, then the request it made. The pursuit clock stands still while cooling down, and for the whole of a
    /// race that is not a pursuit event.
    pub(super) fn tick_support(&mut self, dt: f32, seen: bool, level: u32, random: [f32; 2]) {
        let before = self.pursuit_time;
        if self.cooldown.status() != blackbox_pursuit::CooldownStatus::CoolDown && self.stats_accumulate() {
            self.pursuit_time += dt;
        }
        self.tick_rep(before, dt, seen, level);
        self.support_timer -= dt;
        // A met heavy roadblock request is active for its duration and no other ground support is rolled meanwhile.
        if self.heavy_roadblock_active(dt) {
            return;
        }
        // An elapsed check waits for the next sighting instead of being spent while the player is out of sight.
        if !seen || self.support_busy() || self.support_requested.is_some() || self.support_timer > 0.0 {
            return;
        }
        self.support_timer = SUPPORT_CHECK;
        if self.pursuit_time < self.support_minimum_delay(level) {
            return;
        }
        let Some(request) = self.support_roll(level, random) else { return };
        match request.strategy {
            Strategy::HeavyRoadblock => {
                self.roadblock_requested = true;
                self.roadblock.duration = request.duration;
            }
            strategy => {
                log::info!("support: {strategy:?} rolled for the chase");
                self.support_requested = Some(request);
            }
        }
    }

    /// The roll: the priority check of the leader options (once per heat, the first check after a leader option's
    /// priority time), then the base roll over the heavy options (none while a roadblock stands) and the leader options.
    /// The priority and base selection have independent random samples.
    fn support_roll(&mut self, level: u32, random: [f32; 2]) -> Option<Request> {
        if self.priority_heat != level {
            self.priority_heat = level;
            self.priority_done = false;
        }
        let leaders = self.leader_options(level);
        if !self.priority_done && leaders.iter().any(|&(_, _, time)| time < self.pursuit_time) {
            self.priority_done = true;
            if let Some(request) = blackbox_pursuit::support::priority(&leaders, self.pursuit_time, random[0]) {
                return Some(request);
            }
        }
        let leader_options: Vec<Option_> = leaders.iter().map(|&(option, _, _)| option).collect();
        blackbox_pursuit::support::roll(&self.heavy_options(level), &leader_options, random[1], self.roadblock_standing)
    }

    /// The ram or leader request the roll made since the last call, for the chase to take (`TrafficWorld::ask_support`).
    pub fn take_support_request(&mut self) -> Option<Request> {
        self.support_requested.take()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{sensed, view};
    use super::*;
    use blackbox_pursuit::CooldownStatus;

    #[test]
    fn a_check_that_elapses_out_of_sight_is_made_at_the_next_sighting() {
        let mut police = Police::default();
        police.begin(5);
        police.pursuit_time = 1000.0;
        police.tick_support(SUPPORT_CHECK + 1.0, false, 5, [0.99; 2]);
        assert!(police.support_timer < 0.0, "an elapsed check is kept while the player is out of sight");
        police.tick_support(0.1, true, 5, [0.99; 2]);
        assert_eq!(police.support_timer, SUPPORT_CHECK, "and made on the first sighting");
    }

    #[test]
    fn a_race_that_is_not_a_pursuit_event_freezes_the_clock_and_counts_no_wrecked_cop() {
        use super::super::PursuitContext;
        let race = PursuitContext { racing: true, race_heat_active: true, ..Default::default() };
        for (context, runs) in [(race, false), (PursuitContext { pursuit_event: true, ..race }, true)] {
            let mut police = Police::default();
            police.set_pursuit_context(context);
            police.begin(5);
            for _ in 0..40 {
                police.update(0.5, true, &view(10.0), sensed(true));
            }
            police.record_wreck("copmidsize");
            assert_eq!(police.pursuit_time > 0.0, runs, "{context:?}");
            assert_eq!(police.cops_destroyed(), u32::from(runs), "{context:?}");
            assert_eq!(police.last_takedown().is_some(), runs, "{context:?}");
        }
    }

    #[test]
    fn the_pursuit_clock_stands_still_while_cooling_down() {
        let mut police = Police::default();
        police.begin(5);
        police.update(1.0, true, &view(10.0), sensed(true));
        for _ in 0..240 {
            police.update(0.05, true, &view(10.0), sensed(false));
        }
        assert_eq!(police.cooldown_status(), CooldownStatus::CoolDown);
        let at = police.pursuit_time;
        for _ in 0..20 {
            police.update(0.05, true, &view(10.0), sensed(false));
        }
        assert_eq!(police.cooldown_status(), CooldownStatus::CoolDown);
        assert_eq!(police.pursuit_time, at, "no pursuit time passes in the cool-down");
    }
}

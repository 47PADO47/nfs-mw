//! A race start discards the old pursuit without treating it as an escape or a bust, and keeps the cops out for a
//! while (`docs/specs/ai-pursuit-context.md`, "Start" and "Restart").
use super::super::TrafficWorld;

/// Which race resets the police; it decides how long the cops stay out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::scenes::world) enum RaceReset {
    /// A race engaged in the world: the free-roam lockout, 120 s.
    World,
    /// A race started from a menu: 60 s.
    Menu,
    /// A pursuit challenge: no lockout, its chase starts at once.
    Challenge,
}

impl TrafficWorld {
    pub(in crate::scenes::world) fn reset_race_police(&mut self, reset: RaceReset) {
        self.stop_pursuit();
        self.cops.requests = Default::default();
        self.cops.unlock();
        match reset {
            RaceReset::World => self.cops.lock_out_in(true),
            RaceReset::Menu => self.cops.lock_out_in(false),
            RaceReset::Challenge => self.cops.roam.restart(),
        }
        self.police.reset_chase();
        self.police.seen = false;
        self.police.heli = None;
        self.roadblocks.begin_chase();
    }

    /// `LockoutCops(true)` after an evade or a paid ticket: the free-roam time, or 60 s inside a race that was
    /// started from a menu.
    pub(in crate::scenes::world::ai) fn lock_out_cops(&mut self) {
        self.cops.lock_out_in(self.police.pursuit_context().roaming());
    }

    /// The race is over and the world is free roam again: unless a chase is on, the cops stay out for the free-roam
    /// lockout. A chase that is on goes on.
    pub(in crate::scenes::world) fn lock_out_after_race(&mut self) {
        if !self.is_pursuing() {
            self.cops.lock_out();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{sensed, view};
    use super::*;
    use blackbox_pursuit::{CooldownStatus, EndReason};

    #[test]
    fn a_heat_one_free_roam_escape_has_thirteen_seconds_of_visible_cooldown() {
        let mut police = super::super::Police::default();
        police.begin(1);
        police.update(super::super::observation::DECISION_PERIOD, true, &view(10.0), sensed(true));
        for _ in 0..275 {
            police.update(0.05, true, &view(10.0), sensed(false));
        }
        assert_eq!(police.cooldown_status(), CooldownStatus::CoolDown);
        assert!((police.cooldown_bar() - 0.5).abs() < 0.01, "bar {}", police.cooldown_bar());
        for _ in 0..132 {
            police.update(0.05, true, &view(10.0), sensed(false));
        }
        assert_eq!(police.cooldown_status(), CooldownStatus::Evaded);
    }

    #[test]
    fn restart_clears_the_escape_timer_and_respects_the_challenge_exception() {
        let mut world = TrafficWorld::new(blackbox_roads::RoadNetwork {
            nodes: vec![],
            segments: vec![],
            profiles: vec![],
            roads: vec![],
        });
        for (reset, lockout) in [(RaceReset::Menu, 60.0), (RaceReset::Challenge, 0.0), (RaceReset::World, 120.0)] {
            world.police.begin(1);
            world.police.update(1.0, true, &view(10.0), sensed(true));
            for _ in 0..240 {
                world.police.update(0.05, true, &view(10.0), sensed(false));
            }
            assert_eq!(world.cooldown_status(), CooldownStatus::CoolDown);
            assert!(world.cooldown_bar() > 0.0);
            world.reset_race_police(reset);
            assert_eq!(world.cooldown_bar(), 0.0);
            assert_eq!(world.cooldown_status(), CooldownStatus::InitialChase);
            assert_eq!(world.end_reason(), EndReason::None);
            assert_eq!(world.police.level(), None);
            assert_eq!(world.cop_lockout_left(), lockout, "{reset:?}");
        }
    }

    #[test]
    fn the_end_of_a_race_locks_the_cops_out_unless_a_chase_is_on() {
        let mut world = TrafficWorld::new(blackbox_roads::RoadNetwork {
            nodes: vec![],
            segments: vec![],
            profiles: vec![],
            roads: vec![],
        });
        world.lock_out_after_race();
        assert_eq!(world.cop_lockout_left(), 120.0);
        let table = [2.0; blackbox_vehicle::performance::TABLE_SIZE];
        let player = blackbox_vehicle::performance::Performance {
            top_speed: 60.0,
            acceleration: table,
            start_grip: 1.0,
            end_grip: 1.0,
        };
        world.start_pursuit(1, Vec::new(), player);
        assert_eq!(world.cop_lockout_left(), 0.0, "a chase clears the lockout");
        world.lock_out_after_race();
        assert_eq!(world.cop_lockout_left(), 0.0, "and the end of the race leaves a running chase alone");
        assert!(world.is_pursuing());
    }

    #[test]
    fn an_escape_inside_a_menu_race_locks_the_cops_out_for_a_minute() {
        use super::super::PursuitContext;
        let race = PursuitContext { racing: true, ..Default::default() };
        for (context, lockout) in [
            (PursuitContext::default(), 120.0),
            (race, 120.0),
            (PursuitContext { startup_race: true, ..race }, 60.0),
            (PursuitContext { startup_race: true, ..Default::default() }, 120.0),
        ] {
            let mut world = TrafficWorld::new(blackbox_roads::RoadNetwork {
                nodes: vec![],
                segments: vec![],
                profiles: vec![],
                roads: vec![],
            });
            world.police.set_pursuit_context(context);
            world.police.begin(1);
            world.end_pursuit(EndReason::Evaded);
            assert_eq!(world.cop_lockout_left(), lockout, "{context:?}");
        }
    }
}

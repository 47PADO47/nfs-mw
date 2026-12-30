//! Asking about the race in progress and running it again: the pause menu's Resume Race / Restart items.
//! Spec: `docs/specs/race-restart.md`; the executable's side is in `docs/provenance/race-restart.md`.

use blackbox_pursuit::EndReason;
use blackbox_race::Course;
use nfsmw_data::gameplay::Race;

use super::{RaceOptions, RaceSession};
use crate::career::CareerRequest;
use crate::scenes::world::WorldScene;
use crate::scenes::world::ai::RaceReset;
use crate::scenes::world::road::Spawn;

/// What a restart runs again: the race, the options it was started with and the course a mod gave it.
pub(in crate::scenes::world) type Kit = (Race, RaceOptions, Option<Course>);

/// What running `session` again takes, whatever its stage: the post-race screen's Restart asks for it after the result.
pub(super) fn again_kit(session: &RaceSession) -> Kit {
    (session.origin.race.clone(), session.options, session.origin.course.clone())
}

/// The race and options to start `session` again, or `None` once its result is fixed (the career has been told by then,
/// and the post-race screen's own Restart is the way to go again).
fn restart_kit(session: &RaceSession) -> Option<Kit> {
    session.stage.is_live().then(|| again_kit(session))
}

impl WorldScene {
    /// Whether the pause menu offers Resume Race and Restart: a race is staged (asked for and waiting for the grid, on the
    /// grid, counting down) or running, and its result is not fixed yet. Pursuit challenges are races; the free-roam
    /// speed traps and the career's events that are not races have no session, so they are not.
    pub(in crate::scenes::world) fn race_in_progress(&self) -> bool {
        match self.race.as_ref() {
            Some(session) => session.stage.is_live(),
            None => self.queued_race.is_some(),
        }
    }

    /// Runs the race in progress again from its grid with the same parameters. The racers, the clock, the checkpoints, the
    /// laps and the place are made again; the player's car goes back to the start; the cops are reset. The career is not
    /// entered again (no autosave at the event start, no roaming autosave) and nothing is paid: the result is applied
    /// only when a race finishes, and this one did not. `false` when there is no race to restart.
    pub(in crate::scenes::world) fn restart_race_now(&mut self) -> bool {
        if self.forfeit_road() {
            return true;
        }
        // A race that is only asked for starts from its grid anyway.
        if self.race.is_none() {
            return self.queued_race.is_some();
        }
        let Some(mut session) = self.race.take_if(|s| s.stage.is_live()) else { return false };
        let Some((race, options, course)) = restart_kit(&session) else { return false };
        log::info!("race: {} restarts", session.name);
        self.update_career_difficulty(&mut session, super::adaptive::Decision::Restart);
        self.release_race(&mut session);
        // The original resets the cops as the restart begins (`ResetCopsForRestart`): a chase, its roadblocks and spike
        // strips end, so the new start is clear of them.
        self.reset_race_police(&session);
        // The same two players race again.
        self.queued_split = self.split.as_ref().map(|split| split.setup.clone());
        if let Err(why) = self.begin_again((race, options, course)) {
            log::warn!("race {}: the restart did not start: {why}", session.name);
        }
        true
    }

    /// The pause menu's Quit to Free Roam: the race in progress ends with no result where the car stands. After a bust the
    /// police go too, as they do for a restart. `false` when no race is in progress.
    pub(in crate::scenes::world) fn quit_race_to_free_roam(&mut self) -> bool {
        if self.forfeit_road() {
            return true;
        }
        if !self.race_in_progress() {
            return false;
        }
        if let Some(traffic) = self.traffic.as_mut().filter(|traffic| traffic.end_reason() == EndReason::Busted) {
            traffic.reset_race_police(RaceReset::World);
        }
        let queued = self.queued_race.take().is_some();
        self.queued_again = None;
        self.abandon_race() || queued
    }

    /// Asks for the restart menu once the arrest scene of a bust in a race is over. A race that has its result keeps its
    /// own results screen.
    pub(in crate::scenes::world) fn report_race_bust(&mut self) {
        let caught = self.traffic.as_mut().is_some_and(|traffic| traffic.take_race_bust());
        if !caught || !self.race_in_progress() || self.final_loss_camera().is_some() {
            return;
        }
        log::info!("busted in a race: the restart menu follows");
        self.career.requests.push_back(CareerRequest::RaceBusted);
    }

    /// Readies the world and the lead's car for a start, the first as much as a restart: every prop is back in place
    /// and every breaker icon shown, and the car goes to `spawn` repaired, with a full nitrous tank and a full
    /// Speedbreaker meter, as the original prepares every racer (`docs/specs/race-restart.md` section 2).
    pub(in crate::scenes::world) fn ready_race_start(&mut self, spawn: Spawn, speed: f32, held: bool, drag: bool) {
        let (_, props) = self.residency.world_parts();
        props.restore_all();
        self.breaker_icons.show_all();
        let Some(drive) = self.players.lead_mut() else { return };
        drive.set_launch_mode(drag);
        drive.place_exactly(spawn, speed);
        drive.prepare_for_race();
        drive.stage_race(held, self.physics.database());
    }

    pub(super) fn reset_race_police(&mut self, session: &RaceSession) {
        if let Some(traffic) = self.traffic.as_mut() {
            let challenge = session.challenge.is_some() || session.kind == nfsmw_data::gameplay::RaceType::Challenge;
            traffic.reset_race_police(match (challenge, session.options.from_menu) {
                (true, _) => RaceReset::Challenge,
                (false, true) => RaceReset::Menu,
                (false, false) => RaceReset::World,
            });
        }
    }

    /// Starts `kit` as a restart: from the pre-race state, past the intro's tutorial, messages, movie and cutscene
    /// (`docs/specs/race-wrongway.md` section 3). The pause menu's Restart and the post-race screen's both come here.
    pub(in crate::scenes::world) fn begin_again(&mut self, (race, options, course): Kit) -> Result<String, String> {
        let line = self.begin_race(race, options, course)?;
        if let Some(started) = self.race.as_mut() {
            started.restarted = true;
            // A challenge builds its intro immediately, before this restart flag is set.
            if started.challenge.is_some() {
                started.stage = super::Stage::Running;
            }
        }
        // The original's restart also takes the skid marks off the road.
        if let Some(drive) = self.players.lead_mut() {
            drive.effects.clear();
        }
        Ok(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::world::race::intro::intro_queue;
    use crate::scenes::world::race::{Banner, Origin, Stage};
    use blackbox_race::Gate;
    use glam::Vec3;
    use nfsmw_data::gameplay::{RaceParams, RaceType};

    fn race() -> Race {
        Race {
            key: 7,
            name: "race_bin_10/10_2_1_sprint".into(),
            event: None,
            event_icon: "p2p".into(),
            race_type: Some(RaceType::Sprint),
            region: None,
            laps: 1,
            start: None,
            finish: None,
            checkpoints: Vec::new(),
            barriers: Vec::new(),
            params: RaceParams::default(),
            story: Default::default(),
        }
    }

    fn session(stage: Stage, options: RaceOptions, course: Option<Course>) -> RaceSession {
        RaceSession {
            name: "race_bin_10/10_2_1_sprint".into(),
            event: "10.2.1".into(),
            kind: RaceType::Sprint,
            options,
            stage,
            engine: None,
            plan: Vec::new(),
            setup: None,
            previous_traffic: None,
            glue: Vec::new(),
            adaptive_decided: false,
            catch_up: false,
            player_top_speed_rating: 1.0,
            demo_clock: 0.0,
            lane: Default::default(),
            log_clock: 0.0,
            banner: Banner::default(),
            launch_banner: Banner::default(),
            next_toll: Default::default(),
            lap_mark: 0.0,
            result: None,
            report: None,
            chain: None,
            cash_value: 0.0,
            pool: Vec::new(),
            challenge: None,
            origin: Origin { race: race(), course },
            route: None,
            map_route: None,
            shortcuts: Vec::new(),
            shortcut_seed: 0,
            trial: None,
            restarted: false,
            map: crate::hud::MapSource::default(),
            walls: Default::default(),
            deferred_walls: Vec::new(),
            collisions: 0,
        }
    }

    #[test]
    fn the_hud_gets_the_race_route_only_during_a_race() {
        use crate::hud::{RaceRoute, RaceRouteHandle};
        use crate::scenes::world::race::map_route_of;
        assert_eq!(map_route_of(None), None, "no race, no route on the map");
        let without = session(Stage::Running, RaceOptions::default(), None);
        assert_eq!(map_route_of(Some(&without)), None, "a race with no road network has none");
        let lap = RaceRoute::from_samples(vec![([0.0, 0.0], 0.0), ([10.0, 0.0], 10.0)], 10.0, 10.0, false).unwrap();
        let handle = RaceRouteHandle::new(lap);
        let mut running = session(Stage::Running, RaceOptions::default(), None);
        running.map_route = Some(handle.clone());
        assert_eq!(map_route_of(Some(&running)), Some(handle), "the session's own route, shared");
    }

    #[test]
    fn only_a_pursuit_race_or_a_challenge_has_police() {
        let plain = session(Stage::Running, RaceOptions::default(), None);
        assert!(!plain.has_police(), "an ordinary race, whatever its CopsInRace says");
        let mut pursuit = session(Stage::Running, RaceOptions::default(), None);
        pursuit.origin.race.params.pursuit_race = true;
        assert!(pursuit.has_police());
    }

    #[test]
    fn a_race_is_live_until_its_result_is_fixed() {
        assert!(Stage::Loading { waited: 3.0 }.is_live(), "staged: waiting for the grid");
        assert!(Stage::Running.is_live(), "the countdown and the race itself");
        assert!(!Stage::Results { left: 2.0 }.is_live(), "the race-over message: the result is fixed");
        assert!(!Stage::PostRace { left: 5.0 }.is_live(), "the post-race screen has the race");
    }

    #[test]
    fn a_restart_runs_the_same_race_with_the_same_options_and_course() {
        let options =
            RaceOptions { laps: Some(3), opponents: Some(2), career: true, cash: Some(900.0), ..Default::default() };
        let gate = Gate::new(Vec3::ZERO, Vec3::Z, Vec3::Y, [2.0, 40.0, 10.0]);
        let course = Course::new(Vec3::ZERO, vec![gate], None, 3);
        let live = session(Stage::Running, options, Some(course.clone()));
        let (again, kept, given) = restart_kit(&live).expect("a running race restarts");
        assert_eq!(again.name, "race_bin_10/10_2_1_sprint");
        assert_eq!(kept, options, "a career race stays a career race, with the cash and laps it had");
        assert_eq!(given, Some(course), "a mod's course is not made again from the install's data");
        let plain = session(Stage::Loading { waited: 0.0 }, RaceOptions::default(), None);
        assert_eq!(restart_kit(&plain).map(|kit| kit.2), Some(None), "a stock race builds its course from the data");
    }

    #[test]
    fn the_final_pursuit_restarts_until_it_has_entered_results() {
        let options = RaceOptions { career: true, ..Default::default() };
        let mut run = session(Stage::Running, options, None);
        run.origin.race.name = "race_bin_01/epic_pursuit".into();
        run.origin.race.race_type = Some(RaceType::Challenge);
        let (race, kept, _) = restart_kit(&run).unwrap();
        assert!(super::super::final_race::is_final_race(&race));
        assert_eq!(kept, options);
        run.stage = Stage::Results { left: 3.0 };
        assert!(restart_kit(&run).is_none());
    }
    #[test]
    fn a_restart_goes_back_past_the_intro() {
        // A career race plays its tutorial and messages before the grid; its restart enters the pre-race state of the
        // original, which comes after them (`docs/specs/race-wrongway.md` section 3).
        let options = RaceOptions { career: true, ..Default::default() };
        let mut again = session(Stage::Loading { waited: 0.0 }, options, None);
        assert!(!intro_queue(&again).is_empty(), "the first start has its intro");
        again.restarted = true;
        assert!(intro_queue(&again).is_empty(), "the restart counts down at once");
    }

    #[test]
    fn the_post_race_restart_runs_the_same_race_on_the_same_course() {
        let gate = Gate::new(Vec3::ZERO, Vec3::Z, Vec3::Y, [2.0, 40.0, 10.0]);
        let course = Course::new(Vec3::ZERO, vec![gate], None, 3);
        let options = RaceOptions { career: true, laps: Some(2), ..Default::default() };
        let done = session(Stage::PostRace { left: 1.0 }, options, Some(course.clone()));
        let (again, kept, given) = again_kit(&done);
        assert_eq!(again.name, "race_bin_10/10_2_1_sprint");
        assert_eq!(kept, options);
        assert_eq!(given, Some(course), "a mod's course survives the post-race restart");
    }

    #[test]
    fn a_race_with_a_fixed_result_has_nothing_to_restart() {
        let done = session(Stage::Results { left: 1.0 }, RaceOptions { career: true, ..Default::default() }, None);
        assert!(restart_kit(&done).is_none(), "restarting after the finish would pay the win twice");
        assert!(restart_kit(&session(Stage::PostRace { left: 1.0 }, RaceOptions::default(), None)).is_none());
    }
}

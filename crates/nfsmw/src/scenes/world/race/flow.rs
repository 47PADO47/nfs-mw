//! The running stage: the clock, the racers' positions, the checkpoints, the goals of the opponents and the catch-up.

use blackbox_race::{Phase, Race, RaceEvent};
use glam::Vec3;

use super::wrong_way::{Tick, tick_of};
use super::{Banner, RaceSession, Stage, setup};
use crate::hud::{Count, LABEL_KMH, game_word};
use crate::i18n::t;
use crate::input::{Action, ActionState};
use crate::scenes::world::{WorldScene, space};

/// Seconds the world waits for a front end to show the post-race screen before it ends the race (a run without one).
const POST_RACE_WAIT: f32 = 10.0;
/// Seconds the banner of a checkpoint or lap stays.
const BANNER_SECS: f32 = 1.5;
/// Seconds the GO stays: the length of the HUD's `GO` script (3200 ms, `docs/provenance/race-mode.md` section 9).
const GO_SECS: f32 = 3.0;
/// The language labels of the race-over banners: `HUD_FINISH_TIME_UP`, `HUD_FINISHED` and
/// `HUD_FINISH_YOU_WERE_KNOCKED_OUT`.
const LABEL_TIME_UP: u32 = 0x556E_D1B2;
const LABEL_FINISHED: u32 = 0x527D_89C9;
const LABEL_KNOCKED_OUT: u32 = 0x0E2F_1243;

impl WorldScene {
    /// One frame of the race: loading, a challenge or the result card, on the real frame time `frame_dt` (the result
    /// card and the loading wait use real time). A running race steps in [`WorldScene::race_tick`] instead.
    pub(in crate::scenes::world) fn update_race(
        &mut self,
        renderer: &mut dyn blackbox_gfx::RenderBackend,
        input: &ActionState,
        frame_dt: f32,
    ) {
        self.update_race_mods();
        self.queue_run_race();
        self.start_queued_race(renderer);
        self.check_run_race_started();
        let Some(mut session) = self.race.take() else { return };
        let keep = match session.stage {
            Stage::Loading { .. } => self.race_loading(&mut session, frame_dt),
            Stage::Intro { .. } => self.race_intro(&mut session, frame_dt),
            Stage::Staged { .. } => true,
            // `frame_dt` is 0 while the world is frozen (a scene or a story movie plays), so the challenge's clock stops.
            Stage::Running if session.challenge.is_some() => self.challenge_running(renderer, &mut session, frame_dt),
            Stage::Running => self.heat_chase_frame(renderer, &mut session),
            Stage::Results { .. } => self.race_results(&mut session, input, frame_dt),
            Stage::PostRace { .. } => self.race_post(&mut session, frame_dt),
            Stage::Outro { .. } => self.race_outro(&mut session, frame_dt),
        };
        session.banner.left = (session.banner.left - frame_dt).max(0.0);
        session.launch_banner.left = (session.launch_banner.left - frame_dt).max(0.0);
        self.sync_race_pursuit_context(&session);
        match keep {
            true => self.race = Some(session),
            false => self.end_race(session),
        }
    }

    /// One physics tick of a running race: the clock, the racers' positions and checkpoints, the goals and the catch-up.
    /// It runs inside the tick loop, after the physics and the police, so a crossing is tested at the tick it happens
    /// and the race does not depend on how ticks group into frames (`docs/specs/multiplayer/determinism.md`, D2).
    pub(in crate::scenes::world) fn race_tick_with_delta(&mut self, dt: f32) {
        let Some(mut session) = self.race.take() else { return };
        let tick = match session.stage {
            Stage::Running if session.challenge.is_none() => self.race_running(&mut session, dt),
            _ => Tick::Keep,
        };
        self.sync_race_pursuit_context(&session);
        match tick {
            Tick::Keep => self.race = Some(session),
            Tick::End => self.end_race(session),
            Tick::Restart => {
                // A player went the wrong way: the pause menu's restart, with no message and no fade.
                self.race = Some(session);
                self.restart_race_now();
            }
        }
    }

    /// Starts the race a quick race asked for, as soon as the car exists and no race is running.
    fn start_queued_race(&mut self, renderer: &mut dyn blackbox_gfx::RenderBackend) {
        if self.race.is_some() || self.players.is_empty() {
            return;
        }
        let Some((query, options)) = self.queued_race.take() else { return self.prepared_cars.clear() };
        if options.career
            && let Err(error) = self.prepare_career_car(renderer, &query)
        {
            log::warn!("career: cannot prepare car for {query}: {error:#}");
            return;
        }
        // The post-race screen's Restart queues its race as a restart.
        let started = match self.queued_again.take() {
            Some(kit) => self.begin_again(kit),
            None => self.start_race(&query, options),
        };
        let line = serde_json::json!({"query": query, "career": options.career, "error": started.as_ref().err()});
        crate::parity::career_trace::record(if started.is_ok() { "race_start" } else { "race_start_failed" }, line);
        match started {
            Ok(line) => log::info!("race: {line}"),
            Err(why) => log::warn!("race {query}: {why}"),
        }
    }

    /// The player's place in physics space, once the car stands.
    fn player_physics(&self) -> Option<Vec3> {
        let drive = self.players.lead().filter(|d| d.has_sim() && d.waiting_for_road().is_none())?;
        Some(Vec3::from(space::to_physics(drive.position())))
    }

    fn race_running(&mut self, session: &mut RaceSession, dt: f32) -> Tick {
        let Some(engine) = session.engine.as_mut() else { return Tick::End };
        let mut events = engine.tick(dt);
        self.race_removals(session.kind, engine, &mut events);
        let player = self.player_physics();
        if let Some(position) = player {
            engine.set_speed(0, self.players.lead().map_or(0.0, |d| d.speed().abs()));
            let body = self.players.lead().and_then(|d| d.sim()).map(|sim| sim.body());
            if session.kind == nfsmw_data::gameplay::RaceType::Drag
                && engine.phase() == Phase::Racing
                && engine.racers()[0].racing()
                && let (Some(traffic), Some(body)) = (self.traffic.as_mut(), body)
            {
                traffic.check_drag_triggers(body, dt, self.residency.collision(), &self.physics.surfaces);
            }
            events.extend(engine.move_racer_on_route(
                0,
                position,
                |gate| body.is_some_and(|body| super::gate_contact::touches(gate, body, dt)),
                |course, progress| {
                    super::road_progress::percent(
                        self.traffic.as_ref(),
                        session.route.as_deref(),
                        &session.shortcuts,
                        course,
                        progress,
                        position,
                    )
                },
            ));
        }
        events.extend(self.step_racers(session, dt));
        events.extend(self.coop_dnf(session));
        self.count_collisions(session, &events);
        self.drag_assist(session);
        self.demo_step(session, dt);
        self.race_goals(session);
        self.race_glue(session);
        self.race_log(session, dt);
        let tick = tick_of(&events);
        self.race_events(session, events);
        self.trace_race_sample(session, dt);
        tick
    }

    /// Feeds the engine the places and speeds of the AI racers this tick. Every racer's car drives, near or far (a far
    /// one by its stand-in, `ai/car/stand_in.rs`), so the engine counts a gate only when the car has crossed it.
    fn step_racers(&mut self, session: &mut RaceSession, dt: f32) -> Vec<RaceEvent> {
        let mut events = Vec::new();
        let (Some(engine), Some(traffic)) = (session.engine.as_mut(), self.traffic.as_ref()) else { return events };
        for (id, body, speed) in traffic.race_bodies() {
            if !engine.racers()[id].racing() {
                continue;
            }
            engine.set_speed(id, speed);
            events.extend(engine.move_racer_on_route(
                id,
                body.position,
                |gate| super::gate_contact::touches(gate, body, dt),
                |course, progress| {
                    super::road_progress::percent(
                        Some(traffic),
                        session.route.as_deref(),
                        &session.shortcuts,
                        course,
                        progress,
                        body.position,
                    )
                },
            ));
        }
        events
    }

    /// Include the traffic hit that ended a drag run, even though its racer has just been eliminated.
    fn count_collisions(&mut self, session: &mut RaceSession, events: &[RaceEvent]) {
        let Some(traffic) = self.traffic.as_mut() else { return };
        let hits = traffic.take_traffic_collisions();
        let racing = session.engine.as_ref().is_some_and(|e| e.phase() == Phase::Racing && e.racers()[0].racing());
        let wreck = events.contains(&RaceEvent::KnockedOut { racer: 0 })
            && session.engine.as_ref().is_some_and(|e| e.racers()[0].totalled);
        if racing || wreck {
            session.collisions += hits;
        }
    }

    /// A line per racer every ten seconds at the debug level: where it is, how fast, and how far from its next gate.
    fn race_log(&self, session: &mut RaceSession, dt: f32) {
        session.log_clock += dt;
        if session.log_clock < 10.0 || !log::log_enabled!(log::Level::Debug) {
            return;
        }
        session.log_clock = 0.0;
        let (Some(engine), Some(traffic)) = (session.engine.as_ref(), self.traffic.as_ref()) else { return };
        for (id, position, speed) in traffic.racers() {
            let racer = &engine.racers()[id];
            let gate = next_gate(engine.course(), racer.progress.reached);
            let away = gate.map_or(-1.0, |g| g.distance(position));
            let at = gate.unwrap_or_default();
            log::debug!(
                "race: racer {id} at ({:.0}, {:.0}, {:.0}) {speed:.0} m/s, {:.0}% done, {away:.0} m from its next gate at ({:.0}, {:.0}, {:.0}), {} checkpoint(s)",
                position.x,
                position.y,
                position.z,
                racer.percent,
                at.x,
                at.y,
                at.z,
                racer.progress.reached
            );
        }
    }

    /// Each opponent drives to the next gate of its own progress; one that is done has no goal (`ai/racer.rs`).
    pub(super) fn race_goals(&mut self, session: &RaceSession) {
        let (Some(engine), Some(traffic)) = (session.engine.as_ref(), self.traffic.as_mut()) else { return };
        for (id, racer) in engine.racers().iter().enumerate().skip(1) {
            let goal = match racer.done() {
                true => None,
                false => next_aim(engine.course(), racer.progress.reached),
            };
            if let Some(state) = traffic.racer_mut(id) {
                state.set_goal(goal);
                state.set_finished(racer.finished_at.is_some());
                let next = super::route::leg_of(engine.course(), &racer.progress);
                // The path window includes the following leg. Commit to its
                // fork before the look-ahead crosses it, and keep that choice
                // when the car itself reaches the checkpoint.
                if state.set_leg(next)
                    && let Some(leg) = next
                {
                    super::shortcuts::choose(traffic, session.shortcut_seed, id, leg + 1, &session.shortcuts);
                }
            }
        }
    }

    /// The catch-up: sampled errors and current progress while the player still races.
    fn race_glue(&mut self, session: &mut RaceSession) {
        let (Some(engine), Some(traffic)) = (session.engine.as_ref(), self.traffic.as_mut()) else { return };
        let racers = engine.racers();
        if engine.phase() != Phase::Racing || racers[0].done() {
            return;
        }
        let length = super::road_progress::length(session.route.as_deref(), engine.course());
        let player = racers[0].percent;
        let half = session.kind == nfsmw_data::gameplay::RaceType::SpeedTrap;
        for (id, racer) in racers.iter().enumerate().skip(1).filter(|(_, r)| !r.done()) {
            let emulated = traffic.racer_is_emulated(id);
            if !session.catch_up
                && !emulated
                && let Some(state) = traffic.racer_mut(id)
            {
                state.glue = 0.0;
            }
            let Some(interval) = traffic.racer_decision_interval(id) else { continue };
            let error = blackbox_race::CatchUp::error(length, player, racer.percent, session.player_top_speed_rating);
            let Some(state) = traffic.racer_mut(id) else { continue };
            let skill = session.glue[id].update(error, interval, racer.percent, emulated, session.catch_up);
            let scaled = setup::scale_glue(skill, state.base_skill, half);
            state.set_catch_up(if emulated { skill } else { scaled }, session.glue[id].shortcut_output());
        }
    }

    /// Carries out what the engine raised, in order.
    pub(super) fn race_events(&mut self, session: &mut RaceSession, events: Vec<RaceEvent>) {
        let total_checkpoints = session.engine.as_ref().map_or(0, |e| e.course().checkpoints.len());
        let laps = session.engine.as_ref().map_or(1, |e| e.course().laps);
        for event in events {
            log::debug!("race: {event:?}");
            note_gate(session, &event);
            self.trace_race_event(session, &event);
            if let Some(decision) = super::adaptive::Decision::from_event(&event) {
                self.update_career_difficulty(session, decision);
            }
            self.hud_feed.race_event(&event, total_checkpoints, laps);
            match event {
                RaceEvent::Count(n) => match Count::from_number(n) {
                    Some(step) => flash_count(&mut session.banner, step, 1.0),
                    None => flash(&mut session.banner, n.to_string(), 1.0),
                },
                RaceEvent::Go => {
                    flash_count(&mut session.banner, Count::Go, GO_SECS);
                    if self.release_grid() {
                        flash(&mut session.launch_banner, crate::i18n::game_or_error(0xB1E2_E5C2), 3.2);
                        session.banner.serial = session.launch_banner.serial;
                    }
                }
                RaceEvent::TimeUp => {
                    flash(&mut session.banner, crate::i18n::game_or_error(LABEL_TIME_UP), BANNER_SECS * 2.0)
                }
                RaceEvent::Checkpoint { racer: 0, number } => {
                    let text = t!("race-banner-checkpoint", number = number, total = total_checkpoints);
                    flash(&mut session.banner, text, BANNER_SECS)
                }
                RaceEvent::Lap { racer: 0, lap } => {
                    if let Some(engine) = session.engine.as_ref() {
                        let now = engine.elapsed();
                        crate::frontend::custom_race::records::note_lap(&session.event, now - session.lap_mark);
                        session.lap_mark = now;
                    }
                    flash(&mut session.banner, t!("race-banner-lap", lap = lap + 1, laps = laps), BANNER_SECS)
                }
                RaceEvent::Finished { racer: 0, .. } => {
                    flash(&mut session.banner, crate::i18n::game_or_error(LABEL_FINISHED), BANNER_SECS * 2.0)
                }
                RaceEvent::KnockedOut { racer: 0 } => {
                    flash(&mut session.banner, crate::i18n::game_or_error(LABEL_KNOCKED_OUT), BANNER_SECS * 2.0)
                }
                RaceEvent::Bonus { racer: 0, seconds } => {
                    flash(&mut session.banner, t!("race-banner-bonus", seconds = format!("{seconds:.0}")), BANNER_SECS)
                }
                RaceEvent::SpeedTrap { racer: 0, kmh, .. } => {
                    crate::frontend::custom_race::records::note_speed(&session.event, kmh);
                    let unit = game_word(LABEL_KMH, "KM/H");
                    let text = t!("race-banner-speed-trap", speed = format!("{kmh:.0}"), unit = unit);
                    flash(&mut session.banner, text, 2.4);
                    session.banner.kind =
                        crate::hud::MessageKind::SpeedTrap { mph: (kmh * 0.621_371_2).round() as u32 };
                }
                RaceEvent::KnockedOut { racer } if !session.engine.as_ref().is_some_and(Race::is_over) => {
                    if let Some(traffic) = self.traffic.as_mut() {
                        traffic.remove_racer(racer);
                    }
                }
                RaceEvent::Over => self.finish_race(session),
                RaceEvent::Finished { racer, time } => log::info!("race: racer {racer} finished in {time:.1} s"),
                RaceEvent::Checkpoint { .. }
                | RaceEvent::Lap { .. }
                | RaceEvent::KnockedOut { .. } // Out at the finish: the car stays in the picture.
                | RaceEvent::Bonus { .. }
                | RaceEvent::SpeedTrap { .. }
                | RaceEvent::Reset { .. } => {}
            }
        }
    }

    /// GO: the player's car and the racers' cars are let go.
    fn release_grid(&mut self) -> bool {
        let launched = self.players.lead_mut().is_some_and(|drive| drive.launch_from_grid());
        if let Some(traffic) = self.traffic.as_mut() {
            traffic.release_racers();
        }
        launched
    }

    fn race_results(&mut self, session: &mut RaceSession, input: &ActionState, dt: f32) -> bool {
        let Stage::Results { left } = session.stage else { return true };
        // Network sessions end here and receive the server results separately.
        if !self.rules.race_screens {
            return false;
        }
        let left = left - dt;
        session.stage = Stage::Results { left };
        let impact = self.moment_shots.cams.totalled() && self.moment_shots.cams.playing();
        if left > 0.0 && (impact || !input.just_pressed(Action::Interact)) {
            return true;
        }
        self.moment_shots.cams.end_totalled();
        // A challenge shows pursuit statistics in place of the lap table.
        session.report = match &session.challenge {
            Some(challenge) => challenge.last.map(|pursuit| crate::viewer::RaceReport {
                racers: Vec::new(),
                kind: nfsmw_data::gameplay::RaceType::Sprint,
                laps: 1,
                photo: None,
                pursuit: Some(pursuit),
                retry: Default::default(),
                rival_page: None,
            }),
            None => Self::race_report(session),
        };
        let Some(report) = session.report.as_ref() else { return false };
        // The win photo is the world seen from the replay camera the race names, through the photo screen's window.
        if report.photo.is_some() {
            self.start_photo_shot(session.origin.race.params.finish_camera.as_deref(), session.kind);
        }
        session.stage = Stage::PostRace { left: POST_RACE_WAIT };
        true
    }

    /// The post-race screen is up (the world is frozen then, so this does not run), or no front end takes the report:
    /// the race ends once the wait is over.
    fn race_post(&mut self, session: &mut RaceSession, dt: f32) -> bool {
        let Stage::PostRace { left } = session.stage else { return true };
        let left = left - dt;
        session.stage = Stage::PostRace { left };
        left > 0.0
    }
}

/// The player's checkpoints, finish and the end of the race at the info level, with where the car stands, so a log
/// shows what a run was doing when it ended (`docs/specs/race-goals.md` section 4).
fn note_gate(session: &RaceSession, event: &RaceEvent) {
    let Some(engine) = session.engine.as_ref() else { return };
    let (at, total) = (engine.racers()[0].position, engine.course().checkpoints.len());
    let place = format!("({:.0}, {:.0}, {:.0}) at {:.1} s", at.x, at.y, at.z, engine.elapsed());
    match event {
        RaceEvent::Checkpoint { racer: 0, number } => log::info!("race: checkpoint {number}/{total} {place}"),
        RaceEvent::Finished { racer: 0, .. } => log::info!("race: the player crossed the finish line {place}"),
        RaceEvent::Reset { racer } => log::info!("race: racer {racer} entered a wrong-way zone {place}: restart"),
        RaceEvent::Over => {
            let finished = engine.racers()[0].finished_at.is_some();
            log::info!("race: over {place}, the player {}", if finished { "finished" } else { "did not finish" })
        }
        _ => {}
    }
}

pub(super) fn flash(banner: &mut Banner, text: String, secs: f32) {
    *banner = Banner { text, left: secs, serial: next_banner_serial(), kind: Default::default(), count: None };
}

/// Presentation identities survive race restarts and stay below the reserved result-message range.
fn next_banner_serial() -> u32 {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed) & ((1 << 30) - 1)
}

/// A countdown step as the banner: the countdown group shows it, and its text is the step's own.
fn flash_count(banner: &mut Banner, step: Count, secs: f32) {
    flash(banner, step.text(), secs);
    banner.count = Some(step);
}

/// How far past a gate's centre an opponent aims, metres. A path that ends at the gate would stop the car short of it
/// (a path's end is a dead end), so the racer aims beyond it and crosses it on the way **[unconfirmed]**.
const OVERSHOOT: f32 = 40.0;

/// Where an opponent drives to for the next gate: a point `OVERSHOOT` beyond its centre, along its heading.
pub(super) fn next_aim(course: &blackbox_race::Course, reached: usize) -> Option<Vec3> {
    let gate = course.checkpoints.get(reached).or(course.finish.as_ref())?;
    Some(gate.centre + gate.forward * OVERSHOOT)
}

/// The centre of the next gate in physics space: checkpoint `reached` (0-based), else the finish line.
pub(super) fn next_gate(course: &blackbox_race::Course, reached: usize) -> Option<Vec3> {
    course.checkpoints.get(reached).map(|g| g.centre).or_else(|| course.finish.as_ref().map(|g| g.centre))
}

#[cfg(test)]
mod tests {
    use super::*;
    use blackbox_race::{Course, Gate};

    #[test]
    fn separate_race_sessions_get_distinct_launch_message_identities() {
        let mut first = Banner::default();
        flash_count(&mut first, Count::Go, 3.0);
        flash(&mut first, "launch".into(), 3.2);
        let mut restarted = Banner::default();
        flash_count(&mut restarted, Count::Go, 3.0);
        flash(&mut restarted, "launch".into(), 3.2);
        assert_ne!(first.serial, restarted.serial);
        assert!(first.serial < 1 << 30 && restarted.serial < 1 << 30);
    }

    fn gate(z: f32) -> Gate {
        Gate::new(Vec3::new(0.0, 0.0, z), Vec3::Z, Vec3::Y, [2.0, 40.0, 10.0])
    }

    #[test]
    fn the_next_gate_is_the_next_checkpoint_then_the_finish() {
        let course = Course::new(Vec3::ZERO, vec![gate(10.0), gate(20.0)], Some(gate(30.0)), 1);
        assert_eq!(next_gate(&course, 0).unwrap().z, 10.0);
        assert_eq!(next_gate(&course, 1).unwrap().z, 20.0);
        assert_eq!(next_gate(&course, 2).unwrap().z, 30.0);
        let open = Course { finish: None, ..course };
        assert_eq!(next_gate(&open, 2), None);
    }

    #[test]
    fn an_opponent_aims_past_the_gate_along_its_heading() {
        let course = Course::new(Vec3::ZERO, vec![gate(10.0)], Some(gate(30.0)), 1);
        assert_eq!(next_aim(&course, 0).unwrap(), Vec3::new(0.0, 0.0, 10.0 + OVERSHOOT));
        assert_eq!(next_aim(&course, 1).unwrap().z, 30.0 + OVERSHOOT);
        assert_eq!(next_aim(&course, 2).unwrap().z, 30.0 + OVERSHOOT, "past the last checkpoint it aims at the finish");
    }

    #[test]
    fn a_flash_replaces_the_banner() {
        let mut banner = Banner::default();
        flash(&mut banner, "GO".into(), 1.5);
        assert_eq!((banner.text.as_str(), banner.left), ("GO", 1.5));
        assert_eq!(banner.count, None, "a line is not a countdown step");
        flash_count(&mut banner, Count::Three, 1.0);
        assert_eq!((banner.text.as_str(), banner.count), ("3", Some(Count::Three)));
    }
}

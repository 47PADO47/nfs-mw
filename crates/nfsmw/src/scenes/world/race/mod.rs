//! A race in the world: the player and the AI racers on a course of checkpoints, with the countdown, laps, ranking,
//! the time limit and the result. The rules are `libs/blackbox-race`; this module wires them to the player's car, the
//! computer-driven racers, the minimap, the card and the career. Specs: `docs/specs/race-mode.md`,
//! `docs/specs/ai-racers.md`, `docs/specs/ai-racers-route.md`, `docs/specs/ai-racers-catchup.md`.

mod adaptive;
mod autopilot;
mod barriers;
#[cfg(test)]
mod blacklist_tests;
mod blips;
mod candidates;
mod card;
mod career_car;
pub(in crate::scenes::world) use career_car::story_car;
mod catch_up;
mod challenge;
pub(in crate::scenes::world) mod chase_fade;
mod command;
mod coop_finish;
mod demo;
mod drag;
mod final_race;
mod final_race_events;
mod finish;
mod flares;
mod flow;
mod gate_contact;
mod grid;
mod heat;
mod hold;
mod hud_info;
mod intro;
mod lines;
mod load;
pub(super) mod mods;
mod names;
mod nis_grid;
mod outro;
mod police_context;
mod report;
pub(in crate::scenes::world) mod reset;
mod restart;
mod rival;
mod road_progress;
mod road_run;
pub(in crate::scenes::world) mod route;
pub(in crate::scenes::world) mod scene_report;
pub(in crate::scenes::world) mod scripted_chase;
mod setup;
#[cfg(test)]
mod setup_course_tests;
pub(in crate::scenes::world) mod shortcuts;
pub(in crate::scenes::world) mod sky;
mod split;
pub(in crate::scenes::world) mod sprint_police;
mod start;
mod startable;
#[cfg(test)]
pub(in crate::scenes::world) mod test_roads;
mod trace_rows;
mod traffic;
#[cfg(test)]
pub(in crate::scenes::world) use traffic::installed_tests::installed_race_traffic;
mod unattended;
mod wrong_way;

pub(crate) use adaptive::base_skill;
pub(super) use command::race_command;
pub(super) use flow::next_banner_serial;
pub use grid::MAX_RACERS;
pub(super) use restart::Kit as RestartKit;
pub(in crate::scenes::world) use setup::Opponent;
pub use setup::RaceOptions;
pub use split::SplitSetup;
pub(in crate::scenes::world) use unattended::Unattended;

/// The story's own races, which player 1 drives alone in co-op: the scripted chase and the final race.
pub(in crate::scenes::world) fn is_story_race(race: &nfsmw_data::gameplay::Race) -> bool {
    crate::career::race_event_id(race) == scripted_chase::CHASE_EVENT || final_race::is_final_race(race)
}

use std::collections::VecDeque;

use blackbox_race::{Course, Race};
use nfsmw_career::story::{IntroStep, OutroStep};
use nfsmw_data::gameplay::RaceType;

use crate::scenes::world::road::Spawn;

/// Where the run is.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Stage {
    /// Waiting for the player's car to stand on the grid and the racers' models to load.
    Loading { waited: f32 },
    /// The race's intro, once the racers stand on the grid and before the countdown: the message, the tutorial, the movie
    /// and the NIS (`intro.rs`). `current` is what plays now.
    Intro { steps: VecDeque<IntroStep>, current: intro::Playing },
    /// The countdown and the race itself (the engine's phase tells which).
    Running,
    /// The race-over message is up for this many more seconds (`RaceOverMessageDuration`).
    Results { left: f32 },
    /// The post-race screen has the race: it waits for the front end to take the report and answer. `left` is how long
    /// the world waits for a front end before it ends the race itself (a run with no front end).
    PostRace { left: f32 },
    /// The racers stand on the grid and the countdown waits to be released (`hold.rs`): a session's race starts when the
    /// server says. `lead` is the ticks the countdown takes to reach GO (0 for a rolling start).
    Staged { lead: u32 },
    /// The race's outro, after the post-race answer: the outro NIS, message and movie (`outro.rs`). `won` is whether the
    /// race's chain runs once the outro is over.
    Outro { steps: VecDeque<OutroStep>, current: intro::Playing, won: bool },
}

impl Stage {
    /// The stage's name, for the world's state hash (`state_hash.rs`).
    pub(super) fn name(&self) -> &'static str {
        match self {
            Stage::Loading { .. } => "loading",
            Stage::Intro { .. } => "intro",
            Stage::Staged { .. } => "staged",
            Stage::Running => "running",
            Stage::Results { .. } => "results",
            Stage::PostRace { .. } => "post-race",
            Stage::Outro { .. } => "outro",
        }
    }

    /// The race is staged or on: loading, the intro, counting down or running. Once the result is fixed (`Results`,
    /// `PostRace`) the career has been told and the post-race screen owns the race (`docs/specs/race-restart.md` section 1).
    pub(super) fn is_live(&self) -> bool {
        matches!(self, Stage::Loading { .. } | Stage::Intro { .. } | Stage::Staged { .. } | Stage::Running)
    }
}

/// What a race was started from, kept so a restart runs exactly the same race again (a race a mod registered has no
/// name in the install's data, and its course is not made from it).
pub(super) struct Origin {
    pub race: nfsmw_data::gameplay::Race,
    /// The course a mod gave, when it gave one.
    pub course: Option<Course>,
}

/// One racer's plan: who it is and where it starts. Index 0 is the player.
#[derive(Debug, Clone)]
pub(super) struct RacerPlan {
    pub name: String,
    /// The language label of the name the data fixes for this racer (a Blacklist rival's leaderboard name, or a
    /// character's `RacerName`); `names::name_opponents` turns it into `name`. `None` draws a name from the pool.
    pub name_label: Option<String>,
    /// The `pvehicle` name of the car; `None` for the player.
    pub model: Option<String>,
    /// A separate cached appearance for a generic AI car. Physics and race reports still use model.
    pub appearance: Option<String>,
    pub spawn: Spawn,
    /// The other side of a generated road slot, only until the grid reaches loaded collision.
    pub road_alternate: Option<glam::Vec3>,
    /// The authored rolling speed to apply when the opening NIS hands the car back.
    pub rolling_speed: Option<f32>,
    /// Physical grid position; racer ID zero remains the player.
    pub grid_slot: usize,
    pub skill: f32,
    pub bias: f32,
    /// Models that were tried and failed, so a fallback is not asked for twice.
    pub tried: Vec<String>,
    /// A person drives this racer (split screen's second player): `Some(automatic gearbox)`.
    pub person: Option<bool>,
}

/// Distinguish the two drag eliminations after physics releases the car.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DragLoss {
    Totalled,
    BlownEngine,
}

/// How the player's race ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RaceResult {
    pub drag_loss: Option<DragLoss>,
    /// 1 for first.
    pub place: u32,
    pub racers: usize,
    /// The finish time in seconds; `None` when the player did not finish.
    pub time: Option<f32>,
}

/// A line the card flashes for a moment (GO, a lap time, a knockout).
#[derive(Debug, Clone, Default)]
pub(super) struct Banner {
    /// The line in the language it was raised in.
    pub text: String,
    pub left: f32,
    /// Counts the lines, so the HUD plays a repeated text again.
    pub serial: u32,
    /// The countdown step the line is (3, 2, 1, GO), which the countdown group shows; `None` for every other line.
    pub count: Option<crate::hud::Count>,
    pub kind: crate::hud::MessageKind,
}

pub(super) struct RaceSession {
    pub trial: Option<Box<super::time_trial::Trial>>,
    /// The race's collection name, for example `race_bin_10/10_2_1_sprint`.
    pub name: String,
    /// The career event id, for example `10.2.1`.
    pub event: String,
    /// The minimap's map file while this race runs: the event's own tiles, or the region's variant for a pursuit race
    /// (`docs/specs/race-minimap.md`).
    pub map: crate::hud::MapSource,
    pub kind: RaceType,
    pub options: RaceOptions,
    pub stage: Stage,
    pub engine: Option<Race>,
    pub plan: Vec<RacerPlan>,
    /// The race's setup, kept until the grid is ready.
    pub setup: Option<start::Prepared>,
    /// The traffic count a console command had set before the race, to give back.
    pub previous_traffic: Option<usize>,
    pub glue: Vec<catch_up::Glue>,
    /// The first decisive result sets this before subsequent finish or restart events.
    pub adaptive_decided: bool,
    /// The rubber band is on (`CatchUp`).
    pub catch_up: bool,
    /// Native normalized top-speed rating of the human build, for catch-up error.
    pub player_top_speed_rating: f32,
    /// Seconds since the demo run's last jump.
    pub demo_clock: f32,
    /// The lane of the player's car in a drag race (`drag.rs`).
    pub lane: drag::Lane,
    /// Seconds since the last debug line about the racers.
    pub log_clock: f32,
    pub banner: Banner,
    /// The launch notice can play alongside the GO countdown.
    pub launch_banner: Banner,
    /// The time left to the next tollbooth, said after a time bonus (`lines.rs`).
    next_toll: lines::NextToll,
    /// The race clock at the start of the lap the player is on, for the best lap (`custom_race/records.rs`).
    pub lap_mark: f32,
    pub result: Option<RaceResult>,
    /// The post-race report, built when the race-over message ends and taken by the front end.
    pub report: Option<crate::viewer::RaceReport>,
    /// The race the career runs after this one (`PostRaceActivity`), by name.
    pub chain: Option<String>,
    /// The cash a career win pays.
    pub cash_value: f32,
    /// The stock cars for opponents whose model fails to load.
    pub pool: Vec<String>,
    /// The pursuit challenge being run, for a `challenge` race: it has no engine (`challenge.rs`).
    pub challenge: Option<challenge::Challenge>,
    /// The scenery groups the race's `Barriers` list switched on, put back when the race ends (`barriers.rs`).
    pub walls: barriers::RaceWalls,
    /// The `Barriers` list of a race whose intro plays a NIS: switched on when the intro ends, as the original's
    /// `StartRace` does after the intro (`docs/specs/race-wrongway.md`), so the walls are not in the scene.
    pub deferred_walls: Vec<String>,
    /// How many times the player ran into traffic since GO, for the post-race statistics.
    pub collisions: u32,
    /// The race and course this session was started from, for a restart.
    pub origin: Origin,
    /// The road the opponents follow through every gate of every lap (`route.rs`); `None` without a road network.
    pub route: Option<std::sync::Arc<blackbox_roads::Route>>,
    /// One lap of `route` for the Custom map, built with it (`route.rs`); `None` without a route.
    pub map_route: Option<crate::hud::RaceRouteHandle>,
    /// The route's shortcuts, found at the start with the walls up (`shortcuts.rs`).
    pub shortcuts: Vec<shortcuts::Shortcut>,
    /// The seed of the opponents' shortcut decisions, new for every start of the race.
    pub shortcut_seed: u32,
    /// The session is a restart of a race that ran: the race goes back to its grid and counts down, without its intro
    /// (the restart path of the original enters the pre-race state, `docs/specs/race-wrongway.md` section 3).
    pub restarted: bool,
}

impl RaceSession {
    /// Whether the police are part of this race: the pursuit races, the pursuit challenges and the races with a Heat Level
    /// above None, or a stock race with `CopsInRace` enabled.
    pub fn has_police(&self) -> bool {
        if self.trial.is_some() {
            return false;
        }
        let params = &self.origin.race.params;
        let police = heat::police_of(self.options.heat, params.pursuit_race, params.cops_in_race);
        self.challenge.is_some() || police != heat::Police::CallOff
    }
}

/// The race's route the HUD's map draws: the running session's, none outside a race.
pub(in crate::scenes::world) fn map_route_of(session: Option<&RaceSession>) -> Option<crate::hud::RaceRouteHandle> {
    session.and_then(|session| session.map_route.clone())
}

impl crate::scenes::world::WorldScene {
    /// Whether a race that has no police is on, so the cops are kept out of the world.
    pub(in crate::scenes::world) fn race_bars_cops(&self) -> bool {
        self.race.as_ref().is_some_and(|race| self.bars_cops_in(race))
    }

    /// Whether the race `session` keeps the cops out of the world.
    pub(in crate::scenes::world) fn bars_cops_in(&self, session: &RaceSession) -> bool {
        if session.trial.is_some() {
            return true;
        }
        if session.event == scripted_chase::CHASE_EVENT {
            return self.career.chase.as_ref().is_none_or(|run| !run.cops_allowed());
        }
        if session.options.career
            && session.event == sprint_police::EVENT
            && self.career.sprint_police.as_ref().is_some_and(sprint_police::SprintPolice::enabled)
        {
            return false;
        }
        !session.has_police()
    }
}

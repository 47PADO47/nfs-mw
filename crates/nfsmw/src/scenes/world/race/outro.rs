//! The outro of a race: the steps after the post-race answer (`docs/specs/story-flow.md` section 1.1, states outronis,
//! outro_message and outromovie) and the chain the race leads to (section 1.5). The NIS shell race (16.8.1) enters here
//! from its intro (`intro.rs`).

use std::collections::VecDeque;

use nfsmw_career::story::{OutroStep, chain_after, outro_steps};

use super::intro::{Cue, Playing, Progress, Stand, drive, story_fields};
use super::{RaceSession, Stage};
use crate::career::CareerRequest;
use crate::scenes::world::WorldScene;

/// Puts the race into its outro, with `won` deciding whether the chain runs after it. The outro plays on the next frame.
pub(super) fn begin(session: &mut RaceSession, won: bool) {
    let line = serde_json::json!({"event": session.event, "won": won, "chain": session.chain});
    crate::parity::career_trace::record("race_outro", line);
    session.stage = Stage::Outro { steps: queue(session), current: Playing::Idle, won };
}

/// The steps of a race's outro, in the order they run (`story-flow.md` section 1.1 outronis, outro_message, outromovie).
fn queue(session: &RaceSession) -> VecDeque<OutroStep> {
    let story = &session.origin.race.story;
    outro_steps(&story_fields(story), story.has_outro_marker).into()
}

/// What an outro step asks of the world. The outro cutscene stands where the player's car is (the finish is not a
/// marker the rules name), and its camera track is the first one.
pub(super) fn cue(step: OutroStep) -> Cue {
    match step {
        OutroStep::Nis(scene) => Cue::Nis { scene, track: 0, at: Stand::PlayerCar },
        OutroStep::Message(id) => Cue::Message(id),
        OutroStep::Movie(name) => Cue::Movie(name),
    }
}

/// The race that runs after this one, by its `PostRaceActivity`: only after a won career race, and only when the race
/// names one (`story-flow.md` section 1.5, F-08, F-09). A lost race never reaches it.
pub(super) fn next_race(won: bool, chain: Option<&str>, career: bool) -> Option<String> {
    chain_after(won, chain).filter(|_| career)
}

impl WorldScene {
    /// One frame of the outro. When its steps are over the race ends (the caller ends it) and the chain is queued.
    pub(super) fn race_outro(&mut self, session: &mut RaceSession, dt: f32) -> bool {
        let Stage::Outro { steps, current, won } = &mut session.stage else { return true };
        let won = *won;
        let progress = drive(self, current, dt, &mut || steps.pop_front().map(cue));
        if progress == Progress::Running {
            return true;
        }
        let next = next_race(won, session.chain.as_deref(), session.options.career);
        let line = serde_json::json!({"event": session.event, "won": won, "next": next});
        crate::parity::career_trace::record("race_chain", line);
        if let Some(name) = next {
            self.queued_race = Some((name, session.options));
            self.queued_again = None;
            return false;
        }
        if won
            && session.options.career
            && self.career.handle.with(|c| rival_arrival(&c.blacklist, c.rival_beaten, &session.event)).unwrap_or(false)
        {
            self.career.requests.push_front(CareerRequest::RivalArrival);
        }
        // The last race of the prologue leads to the car lot (`JumpToCarLot`, `story-flow.md` section 2.3 rule 3).
        if won && session.options.career && session.event == super::scripted_chase::CHASE_EVENT {
            self.career.requests.push_back(CareerRequest::FirstCarLot);
        }
        false
    }
}

/// Only the pending rival's own last event can request the sequence. Replays and the finale have no pending rival.
pub(super) fn rival_arrival(blacklist: &nfsmw_career::blacklist::Blacklist, pending: Option<u8>, event: &str) -> bool {
    pending
        .and_then(|bin| blacklist.bin(bin))
        .and_then(|record| record.def.rival_events.last())
        .is_some_and(|last| last == event)
}

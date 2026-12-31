//! The end of a race: the player's result, the career glue and the clean-up.

use blackbox_race::Outcome;

use super::coop_finish::coop_place;
use super::{Banner, DragLoss, RaceResult, RaceSession, Stage};
use crate::scenes::world::WorldScene;

/// Seconds the race-over message stays: `RaceOverMessageDuration` of a race is 3 s (`docs/specs/career-scripts-events.md`
/// section 1.1, read from the career's Lua graph).
pub(super) const RACE_OVER_SECS: f32 = 3.0;
/// Real time from the drag wreck to standings, including the two-second camera cut.
const TOTALLED_SECS: f32 = 3.25;

/// Lap stamps are cumulative. A points event has no best time on the race sheet.
fn career_time(kind: nfsmw_data::gameplay::RaceType, finish: f32, stamps: &[f32]) -> Option<f32> {
    use nfsmw_data::gameplay::RaceType;
    match kind {
        RaceType::Circuit | RaceType::Knockout => {
            let mut last = 0.0;
            let mut best = finish;
            for &stamp in stamps.iter().chain(std::iter::once(&finish)) {
                if stamp > last && stamp <= finish {
                    best = best.min(stamp - last);
                    last = stamp;
                }
            }
            Some(best)
        }
        RaceType::Sprint | RaceType::Drag | RaceType::Tollbooth => Some(finish),
        _ => None,
    }
}

impl WorldScene {
    /// The engine says the race is over: the player's place is fixed, the career hears of it and the card goes up.
    pub(super) fn finish_race(&mut self, session: &mut RaceSession) {
        let Some(engine) = session.engine.as_ref() else { return };
        let outcomes = engine.outcomes();
        let racers = outcomes.len();
        let me = outcomes[0];
        let humans: Vec<Outcome> = outcomes.iter().copied().filter(|o| engine.racers()[o.racer].human).collect();
        // A player who did not finish (out, or the time ran out) counts as last.
        let place = if me.finished { me.place } else { racers as u32 };
        let drag_loss =
            (session.kind == nfsmw_data::gameplay::RaceType::Drag && engine.racers()[0].totalled).then(|| {
                if self.players.lead().and_then(|d| d.sim()).is_some_and(|sim| sim.drag_blown()) {
                    DragLoss::BlownEngine
                } else {
                    DragLoss::Totalled
                }
            });
        session.result = Some(RaceResult { drag_loss, place, racers, time: me.time });
        if let Some(trial) = &mut session.trial
            && let Some(time) = me.time.filter(|_| me.finished)
        {
            trial.finish(time);
        }
        if session.trial.is_none()
            && session.kind != nfsmw_data::gameplay::RaceType::SpeedTrap
            && let Some(time) = me.time.filter(|_| me.finished)
        {
            crate::frontend::custom_race::records::note_time(&session.event, time);
            crate::frontend::custom_race::records::note_lap(&session.event, time - session.lap_mark);
            let stats = &engine.racers()[0].stats;
            // The average is the distance driven over the race time, both as the race recorded them.
            let average = stats.distance / time * 3.6;
            crate::frontend::custom_race::records::note_run(&session.event, average, stats.top_speed * 3.6);
        }
        // Winning capture: the photo opens on the finish frame. Losses retain the Lua race-over interval.
        let photo = me.finished && place == 1 && session.challenge.is_none() && session.trial.is_none();
        let left = match (photo, drag_loss) {
            (true, _) => 0.0,
            (_, Some(DragLoss::Totalled)) => TOTALLED_SECS,
            _ => RACE_OVER_SECS,
        };
        session.stage = Stage::Results { left };
        if session.trial.is_none()
            && let Some(paid) = self.palmont_race_finished(session)
        {
            session.cash_value = paid as f32;
        }
        self.note_race_outcome(session);
        let line = serde_json::json!({"event": session.event, "name": session.name, "place": place, "racers": racers,
            "finished": me.finished, "time": me.time, "career": session.options.career});
        crate::parity::career_trace::record("race_over", line);
        session.banner = Banner::default();
        log::info!(
            "race: {} over: place {place}/{racers}{}",
            session.name,
            me.time.map_or_else(String::new, |t| format!(", {t:.1} s"))
        );
        if let Some(drive) = self.players.lead_mut() {
            drive.hold_on_grid(false);
            drive.set_steer_assist(None);
            if drag_loss.is_some()
                && let Some(sim) = drive.sim_mut()
            {
                sim.disable_for_race_loss(true);
            }
        }
        if let Some(traffic) = self.traffic.as_mut() {
            traffic.release_racers();
            for id in 1..racers {
                if let Some(state) = traffic.racer_mut(id) {
                    state.set_goal(None);
                }
            }
        }
        if session.trial.is_some() {
            return;
        }
        if session.options.career {
            // A co-op race credits the career with the best human place; the result card keeps player 1's own.
            let credited = match self.coop.is_some() {
                true => coop_place(&humans, racers),
                false if me.finished => u8::try_from(place).unwrap_or(u8::MAX),
                // A solo timeout has display place 1/1 but earns no win.
                false => 0,
            };
            if let Some(time) = me.time.filter(|time| me.finished && *time > 0.0) {
                let racer = &engine.racers()[0];
                let best = career_time(session.kind, time, &racer.lap_times);
                self.career.handle.with(|career| {
                    let mut nodes = career.settings.nodes();
                    if let Err(why) =
                        nodes.record_run(&session.event, best, racer.stats.top_speed, racer.stats.distance / time)
                    {
                        log::warn!("career race {}: could not store results: {why}", session.event);
                        return;
                    }
                    career.settings.set_nodes(&nodes);
                });
            }
            if self.replaying_final_leg(&session.event) {
                session.cash_value = 0.0;
                return;
            }
            self.career_race_finished(&session.event, credited, session.cash_value);
            // The opening BMW win advances even on the fallback path where Mia's call never starts.
            if me.finished && place == 1 && session.event == super::scripted_chase::OPENING_EVENT {
                super::outro::begin(session, true);
            }
            return;
        }
        // Outside the career a win of the challenge series opens the events it lists. Running out of time alone on
        // the road is last place of one racer, not a win.
        if me.finished && place == 1 {
            crate::frontend::challenge_series::record_win(&session.event);
            crate::frontend::challenge_series::record_profile_reward(
                &session.event,
                &self.career.handle,
                self.career.profiles.as_ref(),
            );
        }
    }

    /// Takes the race down: the racers leave, the traffic count is given back and the car is let go.
    pub(super) fn end_race(&mut self, mut session: RaceSession) {
        self.release_race(&mut session);
        self.unattended_race_ended();
        self.race_hold = false;
        self.race_lead_idle = false;
        self.end_split();
        self.unpark_guest_after_race();
        log::info!("race: {} ended", session.name);
        let line = serde_json::json!({"event": session.event, "stage": format!("{:?}", session.stage),
            "next_queued": self.queued_race.as_ref().map(|(name, _)| name)});
        crate::parity::career_trace::record("race_end", line);
        // The black of a breakdown holds until the next race takes over; with none, the screen comes back.
        if self.queued_race.is_none() {
            self.screen_fade.clear();
        }
        if session.options.career {
            if !session.origin.race.story.dday {
                self.rain.set_story_override(0.0);
            }
            self.career_race_left();
        } else if crate::palmont::is_ours(&session.event) && self.career.handle.is_active() {
            // Its cash is the career's.
            self.career_race_left();
        }
    }

    /// What a race holds on the world, given back: the racers, the race's walls, the traffic count a console command had
    /// set, the grid hold and the drag steering. The career hears nothing: `end_race` adds its roaming autosave, a restart adds none.
    pub(super) fn release_race(&mut self, session: &mut RaceSession) {
        self.moment_shots.cams.end_totalled();
        let had_sprint_police = self.career.sprint_police.take().is_some();
        if (had_sprint_police || session.event == super::scripted_chase::CHASE_EVENT)
            && let Some(traffic) = self.traffic.as_mut()
        {
            traffic.suppress_new_cops(false);
            traffic.cancel_cop_spawns();
        }
        if self.career.chase.take().is_some_and(|run| run.forces_ai_control()) {
            self.release_autopilot();
            self.screen_fade.clear();
        }
        // A race given up in its intro or outro takes the movie or NIS it plays with it.
        if matches!(session.stage, Stage::Intro { .. } | Stage::Outro { .. }) {
            self.stop_nis();
            self.stop_story_movie();
        }
        self.nis.end_countdown_audio();
        self.lower_race_walls(std::mem::take(&mut session.walls));
        // The stage's region gates come back after the race's own walls are down.
        self.restore_region_gates();
        self.finish_flares.clear();
        self.end_photo_shot();
        if let Some(traffic) = self.traffic.as_mut() {
            traffic.clear_racers();
            // The original locks the cops out as the world goes back to free roam, unless the player is being chased.
            traffic.lock_out_after_race();
        }
        if let Err(why) = crate::scenes::world::ai::configure_pursuit_context(self, Default::default()) {
            log::warn!("race: could not restore open-world pursuit data: {why}");
        }
        self.shed_race_sky();
        self.traffic_manual = session.previous_traffic;
        if let Some(drive) = self.players.lead_mut() {
            drive.hold_on_grid(false);
            let knocked_out =
                session.challenge.as_ref().and_then(|c| c.final_run.as_ref()).is_some_and(|run| run.knocked_out());
            if (knocked_out || session.result.is_some_and(|r| r.drag_loss.is_some()))
                && let Some(sim) = drive.sim_mut()
            {
                sim.disable_for_race_loss(false);
            }
            drive.set_launch_mode(false);
            drive.set_steer_assist(None);
        }
    }

    /// Ends the race now, with no result (the console's `race stop`, or the world going away).
    pub(in crate::scenes::world) fn abandon_race(&mut self) -> bool {
        let Some(session) = self.race.take() else { return false };
        self.end_race(session);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::career_time;
    use nfsmw_data::gameplay::RaceType;

    #[test]
    fn race_sheet_uses_best_lap_or_elapsed_time_but_never_turns_a_score_into_seconds() {
        let splits = [81.0, 152.0, 225.0];
        assert_eq!(career_time(RaceType::Circuit, 225.0, &splits), Some(71.0));
        assert_eq!(career_time(RaceType::Knockout, 222.0, &splits[..2]), Some(70.0));
        assert_eq!(career_time(RaceType::Sprint, 225.0, &splits), Some(225.0));
        assert_eq!(career_time(RaceType::SpeedTrap, 225.0, &[]), None);
    }
}

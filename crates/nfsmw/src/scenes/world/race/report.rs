//! The post-race report: the racers' laps and places for `PostRace_Results.fng`, and the screen's answer.

use blackbox_race::Race;
use nfsmw_career::blacklist::FINAL_RACE_EVENT;
use nfsmw_career::story::loss_rule;

use super::{RaceSession, Stage, outro};
use crate::career::CareerRequest;
use crate::frontend::rival_races;
use crate::scenes::world::WorldScene;
use nfsmw_data::gameplay::RaceType;

use crate::viewer::{PhotoKind, PhotoReport, RaceAnswer, RaceReport, ReportLap, ReportRacer, photo_picture};

impl WorldScene {
    /// The report of a finished race, from the engine's lap times.
    pub(super) fn race_report(session: &RaceSession) -> Option<RaceReport> {
        let names: Vec<&str> = session.plan.iter().map(|p| p.name.as_str()).collect();
        let mut report =
            report_of(session.engine.as_ref()?, &names, session.kind, session.cash_value, session.collisions);
        // Career bosses override the course backdrop regardless of the event discipline.
        if let Some(photo) = report.photo.as_mut() {
            let race = &session.origin.race;
            photo.picture = photo_picture(
                race.params.photo_texture.as_deref(),
                photo.kind,
                session.options.career && race.story.boss_race,
            );
            if !session.options.career && !crate::palmont::is_ours(&session.event) {
                photo.cash = 0;
            }
        }
        if let Some(kind) = session.trial.as_ref().and_then(|trial| trial.photo)
            && let Some(photo) = report.photo.as_mut()
        {
            photo.kind = kind;
            photo.picture = kind.default_picture();
            photo.cash = 0;
        }
        // A career race the player did not win asks for a retry when the results are left (`race-loss-retry.md`).
        let won = session.result.is_some_and(|r| r.place == 1 && r.time.is_some());
        let chained = session.chain.as_deref().is_some_and(|name| !name.is_empty());
        report.retry = loss_rule(session.options.career, won, &session.event, chained);
        Some(report)
    }

    /// The report, once, for the front end to show.
    pub(in crate::scenes::world) fn take_race_report(&mut self) -> Option<RaceReport> {
        let session = self.race.as_mut()?;
        let mut report = session.report.take()?;
        // The rival's page is a career page of one player; with a second player the next race follows at once.
        let won = session.result.is_some_and(|r| r.place == 1 && r.time.is_some());
        if won && session.options.career && !self.players.has_guests() {
            let event = &session.event;
            let page = self.career.handle.with(|career| rival_races::after_win(&career.blacklist, event));
            report.rival_page = page.flatten();
        }
        Some(report)
    }

    /// The post-race screen's answer: run the race again, or end it. `false` when no race waits on the screen.
    pub(in crate::scenes::world) fn answer_race(&mut self, answer: RaceAnswer) -> bool {
        if answer == RaceAnswer::Abandon {
            return self.quit_race_to_free_roam();
        }
        let Some(mut session) = self.race.take_if(|s| matches!(s.stage, Stage::PostRace { .. })) else { return false };
        let line = serde_json::json!({"event": session.event, "answer": format!("{answer:?}")});
        crate::parity::career_trace::record("race_answer", line);
        match answer {
            RaceAnswer::Restart => {
                let again = (session.name.clone(), session.options);
                // Started as a restart: no intro cutscene again, and the course a mod gave the race is kept.
                let kit = super::restart::again_kit(&session);
                let split = self.split.as_ref().map(|split| split.setup.clone());
                self.reset_race_police(&session);
                self.end_race(session);
                self.queued_race = Some(again);
                self.queued_again = Some(kit);
                self.queued_split = split;
            }
            RaceAnswer::Exit => {
                // A race is won when it placed first with a time. The outro plays first; the race's chain runs after it
                // (`story-flow.md` sections 1.1 and 1.5). A lost race leaves the chain (`outro.rs`).
                let won = session.result.is_some_and(|r| r.place == 1 && r.time.is_some());
                // The final race's win ends the game: its end-game chain is due now, once the results are answered
                // (`story-flow-2.md` section 5.4, `frontend/flow_endgame.rs`).
                if won && session.options.career && session.event == FINAL_RACE_EVENT {
                    self.career.handle.with(|career| career.mark_career_completed());
                    self.career.requests.push_back(CareerRequest::EndGame);
                }
                outro::begin(&mut session, won);
                self.race = Some(session);
            }
            RaceAnswer::Abandon => self.end_race(session),
        }
        true
    }
}

/// The report of `engine`: a racer's place at the end of a lap is its rank among the racers that had crossed the same
/// lap's line by then.
fn report_of(engine: &Race, names: &[&str], kind: RaceType, cash: f32, collisions: u32) -> RaceReport {
    let outcomes = engine.outcomes();
    let winner = winner_time(engine);
    let racers = engine.racers();
    let report = racers
        .iter()
        .enumerate()
        .map(|(i, racer)| {
            let mut before = 0.0;
            let laps = racer
                .lap_times
                .iter()
                .enumerate()
                .map(|(k, &at)| {
                    let ahead = racers.iter().filter(|q| q.lap_times.get(k).is_some_and(|&t| t < at)).count();
                    let lap = ReportLap { time: at - before, place: ahead as u32 + 1 };
                    before = at;
                    lap
                })
                .collect();
            let me = outcomes.get(i);
            let time = result_time(engine, i, kind);
            let ran = time.or(racer.out_at).unwrap_or_else(|| engine.elapsed());
            ReportRacer {
                name: names.get(i).map_or_else(|| crate::i18n::t!("race-racer-fallback", n = i), |n| (*n).to_owned()),
                place: me.map_or(i as u32 + 1, |o| o.place),
                time,
                laps,
                stats: racer.stats,
                average_speed: racer.stats.average_speed(ran),
                time_behind: time_behind(time, winner),
                collisions: if i == 0 { collisions } else { 0 },
                checkpoints: racer.checkpoint_times.clone(),
                knocked_out: racer.out_at.is_some() && !racer.totalled,
                totalled: racer.totalled,
                traps: racer.traps.slots().to_vec(),
                points_lost: racer.traps.lost(),
            }
        })
        .collect();
    let photo = photo_of(engine, kind, cash);
    RaceReport {
        racers: report,
        kind,
        laps: engine.course().laps.max(1),
        photo,
        pursuit: None,
        retry: Default::default(),
        rival_page: None,
    }
}

/// Project a survivor's timer for a sprint finish or a drag crash, without finishing its car.
/// Specs: `docs/specs/race-reference-followup.md` and `docs/specs/race-mode.md` section 8.
fn result_time(engine: &Race, index: usize, kind: RaceType) -> Option<f32> {
    let racer = engine.racers().get(index)?;
    if let Some(time) = racer.finished_at {
        return Some(time);
    }
    if !engine.is_over() || racer.human || racer.out_at.is_some() {
        return None;
    }
    let project = match kind {
        RaceType::Sprint => engine.racers().iter().any(|r| r.human && r.finished_at.is_some()),
        RaceType::Drag => engine.racers().iter().any(|r| r.human && r.totalled),
        _ => false,
    };
    if !project {
        return None;
    }
    let percent = racer.percent;
    if !percent.is_finite() || percent <= 0.0 || percent >= 100.0 {
        return None;
    }
    let time = engine.elapsed() * 100.0 / percent;
    time.is_finite().then_some(time)
}

/// The finish time of the racer that won, if one finished first.
fn winner_time(engine: &Race) -> Option<f32> {
    engine.outcomes().iter().find(|o| o.place == 1 && o.finished).and_then(|o| o.time)
}

/// Seconds a racer finished behind the winner: none for the winner itself and for a racer with no time.
pub(crate) fn time_behind(time: Option<f32>, winner: Option<f32>) -> Option<f32> {
    let (time, winner) = (time?, winner?);
    let behind = (time - winner).abs();
    if behind <= 0.0 {
        return None;
    }
    Some(behind)
}

/// The winner's finishing speed, or the sum recorded at the cameras in a points race.
fn photo_of(engine: &Race, kind: RaceType, cash: f32) -> Option<PhotoReport> {
    let me = engine.racers().first()?;
    let outcome = engine.outcomes().first().copied()?;
    let time = outcome.time.filter(|_| outcome.finished && outcome.place == 1)?;
    let course = engine.course();
    let average = course.lap_length() * course.laps.max(1) as f32 / time.max(0.001);
    // Some generated courses have no finishing speed sample.
    let at_line = if me.speed > 0.0 { me.speed } else { average };
    let (kind, speed) = match kind {
        RaceType::Drag => (PhotoKind::Drag, at_line),
        RaceType::Tollbooth => (PhotoKind::Tollbooth, at_line),
        RaceType::SpeedTrap => (PhotoKind::SpeedTotal, engine.standings()[0].points),
        _ => (PhotoKind::Sprint, at_line),
    };
    Some(PhotoReport {
        kind,
        picture: kind.default_picture(),
        cash: cash.max(0.0).round() as u32,
        time,
        speed,
        time_left: engine.time_left(),
        bounty: 0,
    })
}

#[cfg(test)]
mod tests {
    use blackbox_race::{Course, Gate, RaceConfig};
    use glam::Vec3;

    use super::*;

    #[test]
    fn a_sprint_projects_unfinished_opponent_times_without_finishing_their_cars() {
        let course = Course::new(Vec3::ZERO, Vec::new(), Some(gate(1000.0)), 1);
        let mut race = Race::new(course, RaceConfig::default(), &[(true, Vec3::ZERO), (false, Vec3::ZERO)]);
        race.start_now();
        race.tick(100.0);
        race.move_racer(1, Vec3::new(0.0, 0.0, 800.0));
        assert_eq!(result_time(&race, 1, RaceType::Sprint), None, "a running race has no projected finish");
        race.set_speed(0, 95.0);
        race.move_racer(0, Vec3::new(0.0, 0.0, 1001.0));
        assert!(race.is_over());
        let report = report_of(&race, &["PLAYER", "RIVAL"], RaceType::Sprint, 0.0, 0);
        assert_eq!(report.racers[1].time, Some(125.0));
        assert_eq!(report.racers[1].time_behind, Some(25.0));
        assert_eq!(report.racers[1].average_speed, 800.0 / 125.0);
        assert_eq!(race.racers()[1].finished_at, None, "a report cannot award a physical finish");
        assert_eq!(result_time(&race, 1, RaceType::Circuit), None, "the observation establishes sprint behavior");
        assert_eq!(report.photo.unwrap().speed, 95.0, "photo uses finish speed rather than 10 m/s average");
    }

    #[test]
    fn drag_crash_reports_the_survivor_without_awarding_a_physical_finish() {
        let course = Course::new(Vec3::ZERO, Vec::new(), Some(gate(1000.0)), 1);
        let mut race = Race::new(course, RaceConfig::default(), &[(true, Vec3::ZERO), (false, Vec3::ZERO)]);
        race.start_now();
        race.tick(12.0);
        race.move_racer(1, Vec3::Z * 400.0);
        race.total_car(0);
        let report = report_of(&race, &["PLAYER", "RIVAL"], RaceType::Drag, 0.0, 1);
        let player = &report.racers[0];
        assert!(player.totalled);
        assert!(!player.knocked_out);
        assert_eq!((player.place, player.time, player.collisions), (2, None, 1));
        assert!(report.photo.is_none());
        assert_eq!(report.racers[1].time, Some(30.0));
        assert!(!report.racers[1].totalled);
        assert_eq!(race.racers()[1].finished_at, None);
    }

    #[test]
    fn a_sprint_does_not_project_zero_progress_or_a_timeout_loss() {
        let course = Course::new(Vec3::ZERO, Vec::new(), Some(gate(1000.0)), 1);
        let mut race = Race::new(course.clone(), RaceConfig::default(), &[(true, Vec3::ZERO), (false, Vec3::ZERO)]);
        race.start_now();
        race.tick(100.0);
        race.move_racer(0, Vec3::new(0.0, 0.0, 1001.0));
        assert_eq!(result_time(&race, 1, RaceType::Sprint), None);
        let config = RaceConfig { time_limit: 1.0, ..Default::default() };
        let mut race = Race::new(course, config, &[(true, Vec3::ZERO), (false, Vec3::ZERO)]);
        race.start_now();
        race.move_racer(1, Vec3::new(0.0, 0.0, 800.0));
        race.tick(2.0);
        assert!(race.is_over());
        assert_eq!(result_time(&race, 1, RaceType::Sprint), None);
        assert_eq!(result_time(&race, 0, RaceType::Sprint), None);
    }

    fn gate(z: f32) -> Gate {
        Gate::new(Vec3::new(0.0, 0.0, z), Vec3::Z, Vec3::Y, [2.0, 40.0, 10.0])
    }

    /// Drives racer `index` along z past every gate of a lap and the line.
    fn lap(race: &mut Race, index: usize) {
        race.place_racer(index, Vec3::ZERO);
        for z in [10.0, 150.0, 250.0, 350.0, 400.0] {
            race.move_racer(index, Vec3::new(0.0, 0.0, z));
        }
    }

    #[test]
    fn the_report_has_each_racers_laps_and_the_place_held_at_each() {
        let course = Course::new(Vec3::ZERO, vec![gate(100.0), gate(200.0)], Some(gate(300.0)), 2);
        let mut race = Race::new(course, RaceConfig::default(), &[(true, Vec3::ZERO), (false, Vec3::ZERO)]);
        race.start_now();
        // The opponent is first over the first line (at 20 s), the player second (at 25 s); the player is first over the
        // second line (at 45 s) and finishes first.
        race.tick(20.0);
        lap(&mut race, 1);
        race.tick(5.0);
        lap(&mut race, 0);
        race.tick(20.0);
        lap(&mut race, 0);
        race.tick(5.0);
        lap(&mut race, 1);
        let report = report_of(&race, &["PLAYER", "RIVAL"], RaceType::Circuit, 500.0, 2);
        assert_eq!(report.racers[0].name, "PLAYER");
        let places: Vec<u32> = report.racers[0].laps.iter().map(|l| l.place).collect();
        assert_eq!(places, [2, 1]);
        assert_eq!(report.racers[0].laps[0].time, 25.0);
        assert_eq!(report.racers[0].laps[1].time, 20.0);
        // The race is over when the player finishes: the opponent's second lap is never counted.
        assert_eq!(report.racers[1].laps.iter().map(|l| l.place).collect::<Vec<_>>(), [1]);
        assert_eq!((report.racers[0].place, report.racers[1].place), (1, 2));
        assert_eq!(report.racers[0].time, Some(45.0));
        assert_eq!((report.racers[0].collisions, report.racers[1].collisions), (2, 0));
        assert_eq!(report.racers[0].time_behind, None, "the winner is behind nobody");
        assert_eq!(report.racers[1].time_behind, None, "a racer without a time has none");
        assert_eq!((report.kind, report.laps), (RaceType::Circuit, 2));
        let photo = report.photo.expect("the player won");
        assert_eq!((photo.kind, photo.cash, photo.time), (PhotoKind::Sprint, 500, 45.0));
        assert!(photo.speed > 0.0);
    }

    #[test]
    fn the_time_behind_is_the_gap_to_the_winner() {
        assert_eq!(time_behind(Some(175.2), Some(172.5)), Some(175.2 - 172.5));
        assert_eq!(time_behind(Some(172.5), Some(172.5)), None);
        assert_eq!(time_behind(None, Some(172.5)), None);
        assert_eq!(time_behind(Some(10.0), None), None);
    }

    #[test]
    fn a_racer_without_a_name_gets_one() {
        let course = Course::new(Vec3::ZERO, vec![gate(100.0)], Some(gate(300.0)), 1);
        let race = Race::new(course, RaceConfig::default(), &[(true, Vec3::ZERO), (false, Vec3::ZERO)]);
        let report = report_of(&race, &["PLAYER"], RaceType::Sprint, 0.0, 0);
        assert_eq!(report.racers[1].name, "Racer 1");
        assert!(report.racers[0].laps.is_empty());
        assert_eq!(report.photo, None, "no photo for a race nobody finished");
    }
}

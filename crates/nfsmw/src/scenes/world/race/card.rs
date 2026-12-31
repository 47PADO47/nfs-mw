//! The race card for the HUD: the place, the lap, the clocks and the banner, built from the race each frame.

use super::{DragLoss, Stage};
use crate::hud::{Count, LeaderEntry, LeaderRow, Leaders, Message, RaceCard, RaceHud, ResultCard};
use crate::scenes::world::WorldScene;
use nfsmw_data::gameplay::RaceType;

/// The serial of the race-over line: past any banner's.
const RESULT_SERIAL: u32 = 1 << 30;

impl WorldScene {
    /// A physical drag wreck owns the camera until its return to the driving HUD.
    pub(in crate::scenes::world) fn totalled_drag(&self) -> bool {
        self.race.as_ref().is_some_and(|session| {
            matches!(session.stage, Stage::Results { .. })
                && session.result.is_some_and(|r| r.drag_loss == Some(DragLoss::Totalled))
        })
    }

    /// The local speed sum after overtime, in the same km/h units as the HUD leaderboard.
    pub(in crate::scenes::world) fn race_card(&self) -> Option<RaceCard> {
        let session = self.race.as_ref()?;
        let engine = session.engine.as_ref()?;
        let points = engine.config().rank_by_points.then(|| points_kmh(engine.standings()[0].points))?;
        matches!(session.stage, Stage::Running).then_some(RaceCard { points: Some(points) })
    }

    /// The line the HUD's generic message group shows: the banner (a lap time, a time bonus), or the race-over message
    /// while it runs. The countdown numbers are the countdown group's.
    pub(in crate::scenes::world) fn race_message(&self) -> Option<Message> {
        self.race_message_for(0)
    }

    /// The same for racer `racer`'s HUD (split screen): their own result, and the GO they share; the other
    /// lines are the first player's.
    pub(in crate::scenes::world) fn race_message_for(&self, racer: usize) -> Option<Message> {
        let session = self.race.as_ref()?;
        if racer > 0 {
            return self.other_racer_message(session, racer);
        }
        if let Some(message) = self.trial_message() {
            return Some(message);
        }
        if let (Stage::Results { .. }, Some(result)) = (&session.stage, session.result) {
            if session.trial.is_some() {
                return None;
            }
            if let Some(reason) = result.drag_loss {
                if self.moment_shots.cams.hides_hud() {
                    return None;
                }
                let line = match reason {
                    DragLoss::Totalled => crate::hud::game_word(0x4BA0_D22F, "Totaled!"),
                    DragLoss::BlownEngine => crate::hud::game_word(0x7449_D26D, "Blown Engine!"),
                };
                return Some(Message::of(RESULT_SERIAL, line, crate::hud::MessageKind::DragLoss));
            }
            let card = ResultCard {
                place: result.place,
                racers: result.racers,
                time: result.time,
                challenge: session.challenge.is_some(),
            };
            // One line for the whole message: its serial is past every banner's.
            return Some(Message::new(RESULT_SERIAL, card.title()));
        }
        if matches!(session.stage, Stage::Results { .. } | Stage::PostRace { .. }) {
            return None;
        }
        let clock = session.engine.as_ref().and_then(|engine| super::lines::clock(session, engine));
        clock.or_else(|| banner_message(&session.banner, &session.launch_banner))
    }

    /// What the HUD package shows of the race: the place, lap, clock, progress and the countdown step.
    pub(in crate::scenes::world) fn race_hud(&self) -> Option<RaceHud> {
        self.race_hud_for(0)
    }

    /// The race card of racer `racer`.
    pub(in crate::scenes::world) fn race_hud_for(&self, racer: usize) -> Option<RaceHud> {
        let session = self.race.as_ref()?;
        if matches!(session.stage, Stage::Intro { .. }) {
            return None;
        }
        if session.result.is_some() && !matches!(session.stage, Stage::Results { .. }) {
            return None;
        }
        let engine = session.engine.as_ref()?;
        let places = engine.places();
        let course = engine.course();
        let me = engine.racers().get(racer)?;
        let laps = course.laps.max(1);
        let count = session.banner.count.filter(|_| session.banner.left > 0.0);
        // A circuit and a knockout say the lap, the others how much of the race is done (the original picks by race type).
        let lapped = matches!(session.kind, RaceType::Circuit | RaceType::Knockout) || course.laps > 1;
        Some(RaceHud {
            place: *places.get(racer)?,
            racers: places.len() as u32,
            lap: lapped.then(|| ((me.progress.laps + 1).min(laps), laps)),
            clock: if engine.has_time_limit() { engine.time_left() } else { engine.elapsed() },
            progress: me.percent / 100.0,
            count,
        })
    }

    /// The leaderboard of the HUD package: the four best placed racers with their progress (`hud/leaders.rs`). Shown from
    /// the countdown to the race-over message, in every race type with more than one racer.
    pub(in crate::scenes::world) fn race_leaders(&self) -> Option<Leaders> {
        self.race_leaders_for(0)
    }

    /// The leaderboard of racer `racer`'s HUD: the same four racers, with that racer marked as the player.
    pub(in crate::scenes::world) fn race_leaders_for(&self, viewer: usize) -> Option<Leaders> {
        let session = self.race.as_ref()?;
        if matches!(session.stage, Stage::Intro { .. }) {
            return None;
        }
        if session.result.is_some() && !matches!(session.stage, Stage::Results { .. }) {
            return None;
        }
        let engine = session.engine.as_ref()?;
        let places = engine.places();
        if session.origin.race.params.pursuit_race {
            return None;
        }
        let scores = engine.config().rank_by_points.then(|| engine.standings());
        let alias = crate::career::CareerHandle::shared().with_loaded(|career| career.alias.clone());
        let entries = engine.racers().iter().enumerate().map(|(i, racer)| {
            let name = match (i, &alias) {
                (0, Some(alias)) if session.plan.get(1).is_none_or(|plan| plan.person.is_none()) => alias.clone(),
                _ => session.plan.get(i).map_or_else(String::new, |p| p.name.clone()),
            };
            let points = scores.as_ref().map_or(0.0, |s| points_kmh(s[i].points));
            LeaderEntry {
                place: places[i],
                player: i == viewer,
                row: LeaderRow {
                    name,
                    percent: racer.percent,
                    points,
                    out: racer.out_at.is_some(),
                    busted: self.traffic.as_ref().is_some_and(|t| t.opponent_busted(i)),
                },
            }
        });
        Some(Leaders::pick(
            entries.collect(),
            super::road_progress::length(session.route.as_deref(), engine.course()),
            engine.config().rank_by_points,
        ))
    }

    /// The line of a second person's HUD: the GO, and their own place once the race is over.
    fn other_racer_message(&self, session: &super::RaceSession, racer: usize) -> Option<Message> {
        let engine = session.engine.as_ref()?;
        if let Stage::Results { .. } = session.stage {
            let outcome = *engine.outcomes().get(racer)?;
            let place = if outcome.finished { outcome.place } else { engine.outcomes().len() as u32 };
            let card = ResultCard { place, racers: engine.outcomes().len(), time: outcome.time, challenge: false };
            return Some(Message::new(RESULT_SERIAL, card.title()));
        }
        let banner = &session.banner;
        if banner.left <= 0.0 || banner.count != Some(Count::Go) {
            return None;
        }
        Some(Message::new(banner.serial, banner.text.clone()))
    }

    /// The single-racer fallback has no alternating leaderboard.
    pub(in crate::scenes::world) fn solo_race_card(&self) -> Option<RaceCard> {
        let engine = self.race.as_ref()?.engine.as_ref()?;
        (engine.racers().len() == 1).then(|| self.race_card()).flatten()
    }

    pub(in crate::scenes::world) fn show_race_card(&self, ctx: &egui::Context) {
        if let Some(card) = self.solo_race_card() {
            crate::hud::show_race_card(ctx, &card);
        }
    }
}

fn points_kmh(mps: f32) -> f32 {
    mps / blackbox_race::KMH_TO_MS
}

fn banner_message(banner: &super::Banner, launch: &super::Banner) -> Option<Message> {
    if launch.left > 0.0 && launch.serial == banner.serial && (banner.count.is_some() || banner.left <= 0.0) {
        return Some(Message::new(launch.serial, launch.text.clone()));
    }
    if banner.left <= 0.0 || banner.count.is_some() {
        return None;
    }
    Some(Message::of(banner.serial, banner.text.clone(), banner.kind))
}

#[test]
fn points_use_the_same_speed_unit_as_the_camera_notice() {
    let mut traps = blackbox_race::SpeedTraps::new(2);
    traps.record(0, 257.0);
    assert!((points_kmh(traps.total()) - 257.0).abs() < 0.001);
    traps.record(1, 200.0);
    assert!((points_kmh(traps.total()) - 457.0).abs() < 0.001);
}

#[cfg(test)]
mod launch_tests {
    use super::super::Banner;
    use super::*;

    #[test]
    fn a_launch_message_coexists_with_go_and_yields_to_a_later_race_notice() {
        let mut banner = Banner { count: Some(Count::Go), left: 3.0, serial: 5, ..Default::default() };
        let mut launch = Banner { text: "launch".into(), left: 3.2, serial: 5, ..Default::default() };
        assert_eq!(banner_message(&banner, &launch), Some(Message::new(5, "launch")));
        assert_eq!(banner.count, Some(Count::Go));
        banner.count = None;
        banner.text = "lap time".into();
        banner.serial = 6;
        assert_eq!(banner_message(&banner, &launch), Some(Message::new(6, "lap time")));
        banner.left = 0.0;
        assert_eq!(banner_message(&banner, &launch), None, "an expired newer notice must not revive the launch");
        launch.left = 0.0;
        assert_eq!(banner_message(&banner, &launch), None);
    }
}

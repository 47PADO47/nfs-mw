//! The post-race results screen (`PostRace_Results.fng`): the standings, the statistics and the stages of the race, one
//! page at a time. The flow opens it with the race's [`RaceReport`] (`Frontend::poll_race`, `Screens::open_with`); the
//! pages' rows are `pages.rs` and the screen's logic is `screen.rs`. What each object is and where the flow comes from:
//! `docs/specs/race-results.md`, `docs/specs/race-mode.md` section 11 and `docs/provenance/race-results-screens.md`.

#[cfg(test)]
mod install_tests;
mod list;
#[cfg(test)]
mod list_tests;
mod pages;
#[cfg(test)]
mod pages_tests;
mod retry;
mod screen;

pub use screen::PostRaceLogic;

use super::career_screens::rival_races::{Place, RivalRaces};
use super::flow::{Frontend, Stage};
use super::ids::screen::{IN_GAME_RIVAL_CHALLENGE, MILESTONE_REWARDS, PHOTO, POST_RACE_PURSUIT, POST_RACE_RESULTS};
use super::logic::{Env, QuitTo, ScreenLogic};
use crate::app::Host;
use crate::viewer::{PursuitReport, RaceAnswer, RaceReport};

/// A time as the pursuit result's text shows it: `mm:ss.cc`.
pub fn lap_time(secs: f32) -> String {
    let hundredths = (secs.max(0.0) * 100.0).round() as u64;
    format!("{:02}:{:02}.{:02}", hundredths / 6000, (hundredths / 100) % 60, hundredths % 100)
}

impl Frontend {
    /// Opens the post-race results when the world's race reaches them: over the frozen game, as the ticket is.
    pub(super) fn poll_race(&mut self, host: &mut Host, env: &mut Env) {
        if self.stage != Stage::Playing {
            return;
        }
        if let Some(rewards) = host.scene.take_rewards_report() {
            log::info!("chase: the rewards screen is up ({} milestones)", rewards.lines.len());
            self.latch = true;
            self.paused.set(true);
            self.stage = Stage::Paused;
            self.screens.set_in_game();
            let logic = super::rewards::RewardsLogic::new(rewards);
            let commands = self.screens.open_with(MILESTONE_REWARDS, Box::new(logic), true, env);
            self.apply(commands, host, env);
            return;
        }
        if let Some(photo) = host.scene.take_trap_photo() {
            log::info!("career: the speed trap photo is up");
            self.open_over_game(PHOTO, Box::new(super::photo::PhotoLogic::for_trap(photo)), host, env);
            return;
        }
        let Some(report) = host.scene.take_race_report() else { return };
        if let Some(pursuit) = report.pursuit {
            log::info!("race: the pursuit result is up");
            let logic = super::pursuit_results::PursuitResultsLogic::new(pursuit);
            self.open_over_game(POST_RACE_PURSUIT, Box::new(logic), host, env);
            return;
        }
        self.rival_page = report.rival_page;
        if let Some(photo) = report.photo {
            log::info!("race: the win photo is up");
            self.open_over_game(PHOTO, Box::new(super::photo::PhotoLogic::for_race(photo, report)), host, env);
            return;
        }
        log::info!("race: the results screen is up ({} racers)", report.racers.len());
        self.open_over_game(POST_RACE_RESULTS, Box::new(PostRaceLogic::new(report)), host, env);
    }

    /// Freezes the game and puts a screen over it.
    pub(super) fn open_over_game(&mut self, name: &str, logic: Box<dyn ScreenLogic>, host: &mut Host, env: &mut Env) {
        self.latch = true;
        self.paused.set(true);
        self.stage = Stage::Paused;
        self.screens.set_in_game();
        let commands = self.screens.open_with(name, logic, true, env);
        self.apply(commands, host, env);
    }

    /// The rival's page of races over the frozen game.
    pub(super) fn show_rival_races(&mut self, bin: u8, place: Place, host: &mut Host, env: &mut Env) {
        log::info!("career: the races of rival {bin} are up ({place:?})");
        self.open_over_game(IN_GAME_RIVAL_CHALLENGE, Box::new(RivalRaces::new(bin, place)), host, env);
    }

    /// The standings of a race, from the photo's Race Stats button.
    pub(super) fn show_results(&mut self, report: RaceReport, host: &mut Host, env: &mut Env) {
        self.screens.set_in_game();
        let commands = self.screens.open_with(POST_RACE_RESULTS, Box::new(PostRaceLogic::new(report)), false, env);
        self.apply(commands, host, env);
    }

    /// A chase's statistics page, from the Continue of the rewards screen of an escape.
    pub(super) fn show_pursuit_results(&mut self, report: PursuitReport, host: &mut Host, env: &mut Env) {
        log::info!("chase: the pursuit statistics are up");
        let logic = super::pursuit_results::PursuitResultsLogic::new(report);
        self.screens.set_in_game();
        let commands = self.screens.open_with(POST_RACE_PURSUIT, Box::new(logic), true, env);
        self.apply(commands, host, env);
    }

    /// The win photo of a race, from the Back of the results its Race Stats button opened. A report with no photo changes
    /// nothing.
    pub(super) fn show_photo(&mut self, report: RaceReport, host: &mut Host, env: &mut Env) {
        if self.screens.previous() == Some(PHOTO) {
            let commands = self.screens.pop(env);
            self.apply(commands, host, env);
            return;
        }
        let Some(photo) = report.photo else { return };
        let logic = super::photo::PhotoLogic::for_race(photo, report);
        let commands = self.screens.open_with(PHOTO, Box::new(logic), true, env);
        self.apply(commands, host, env);
    }

    /// The answer on the results screen: the race runs again or ends, and the game goes on driving.
    pub(super) fn race_answer(&mut self, answer: RaceAnswer, host: &mut Host, env: &mut Env) {
        // The rival's page comes first, once; its Continue gives the same answer again.
        if let Some(bin) = self.rival_page.take().filter(|_| answer == RaceAnswer::Exit) {
            return self.show_rival_races(bin, Place::BetweenRaces, host, env);
        }
        if !host.scene.answer_race(answer) {
            return;
        }
        log::info!("race: the results screen answered {answer:?}");
        // The same race on the same start: no loading screen covers it (`flow_cover.rs`).
        self.restarting = answer == RaceAnswer::Restart;
        match after_answer(answer, self.series.active, self.origin) {
            After::Series => self.show_series(host, env),
            After::QuickRaceMenu => {
                self.save_settings(env.changed);
                self.quit_to(QuitTo::QuickRace, host, env);
            }
            After::Drive => self.resume(),
        }
    }
}

/// Where the game goes after the results screen's answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum After {
    /// The challenge series screen: an event of the series ends there.
    Series,
    /// The Quick Race menu, the world unloaded: a race started from that menu ends there.
    QuickRaceMenu,
    /// Back to driving: free roam after Exit, the same race after Restart.
    Drive,
}

/// The rule: Restart always goes on driving; Exit leaves for the series screen, or for the Quick Race menu when the race
/// was started from it, and goes on in free roam otherwise (a race of the career or of the main menu).
fn after_answer(answer: RaceAnswer, series: bool, origin: QuitTo) -> After {
    if answer == RaceAnswer::Restart {
        return After::Drive;
    }
    if series {
        return After::Series;
    }
    if origin == QuitTo::QuickRace {
        return After::QuickRaceMenu;
    }
    After::Drive
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_goes_back_to_the_menu_the_race_came_from() {
        use RaceAnswer::Exit;
        assert_eq!(after_answer(Exit, false, QuitTo::QuickRace), After::QuickRaceMenu);
        assert_eq!(after_answer(Exit, true, QuitTo::Main), After::Series, "the series keeps its own screen");
        assert_eq!(after_answer(Exit, false, QuitTo::Career), After::Drive, "a career race goes on in free roam");
        assert_eq!(after_answer(Exit, false, QuitTo::Main), After::Drive);
    }

    #[test]
    fn restart_keeps_driving_wherever_the_race_came_from() {
        for origin in [QuitTo::Main, QuitTo::QuickRace, QuitTo::Career] {
            assert_eq!(after_answer(RaceAnswer::Restart, false, origin), After::Drive);
            assert_eq!(after_answer(RaceAnswer::Restart, true, origin), After::Drive);
        }
    }

    #[test]
    fn a_pursuit_time_reads_minutes_seconds_and_hundredths() {
        assert_eq!(lap_time(61.2), "01:01.20");
        assert_eq!(lap_time(0.0), "00:00.00");
        assert_eq!(lap_time(-4.0), "00:00.00");
    }
}

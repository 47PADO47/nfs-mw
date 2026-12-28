//! The career pause shortcut enters the same safe-house menu as a world zone. While a pursuit exists (chasing or cooling
//! down) the original's pause menu has neither Jump to Safe House nor any way into the Blacklist, whose pages start
//! chases, races and rival challenges: the rewrite leaves both out then (`docs/specs/frontend-menus.md`, "Pause menu").

use crate::app::Host;
use crate::frontend::logic::{Env, PauseCtx, QuitTo};

use super::{Frontend, Stage};

impl Frontend {
    pub(super) fn pause_context(&self, host: &Host) -> PauseCtx {
        let race = host.scene.race_active();
        let pursuit = host.scene.pursuit_feed().is_some();
        PauseCtx {
            race,
            free_roam: race && !host.scene.final_pursuit_active() && self.career_past_prologue(),
            busted: false,
            quit: self.origin,
            blacklist: self.pause_blacklist(race).filter(|_| !pursuit),
            tuning: host
                .scene
                .tuning_available()
                .filter(|_| !self.series.active && self.split.is_none() && !self.in_prologue()),
            safe_house: self.pause_safe_house(host),
            pursuit,
            ..super::flow_coop::coop_pause(host)
        }
    }

    pub(super) fn pause_safe_house(&self, host: &Host) -> Option<bool> {
        if host.scene.final_pursuit_active() {
            return None;
        }
        self.career_past_prologue().then_some(())?;
        // Free roam does not offer it during a pursuit; a race does, and is given up by it.
        if !host.scene.race_active() && host.scene.pursuit_feed().is_some() {
            return None;
        }
        // Co-op room entry is not supported.
        Some(host.scene.coop_second_device().is_none())
    }

    /// The career is being played in its prologue, which has neither tuning nor a safe house.
    fn in_prologue(&self) -> bool {
        self.origin == QuitTo::Career && self.career.with(|career| career.stage()).is_some_and(|stage| stage > 15)
    }

    /// The career is being played between its prologue and its final pursuit: a race can be left for the safe house or
    /// free roam, where those two only lead back to the career menu.
    fn career_past_prologue(&self) -> bool {
        self.pause_blacklist(false).is_some() && !self.resume_final_race_due()
    }

    /// The restart menu after a bust in a race.
    pub(super) fn open_restart_menu(&mut self, host: &mut Host, env: &mut Env) {
        log::info!("busted in a race: the restart menu opens");
        let pause_ctx = PauseCtx { busted: true, ..self.pause_context(host) };
        self.open_pause(pause_ctx, host, env);
    }

    /// The race is given up and the game goes on in free roam.
    pub(super) fn quit_race_to_free_roam(&mut self, host: &mut Host, env: &mut Env) {
        if !host.scene.answer_race(crate::viewer::RaceAnswer::Abandon) {
            return;
        }
        self.save_settings(env.changed);
        self.resume();
    }

    pub(super) fn jump_to_safe_house(&mut self, host: &mut Host, env: &mut Env) {
        if self.stage != Stage::Paused || self.pause_safe_house(host) != Some(true) {
            return;
        }
        if !host.scene.prepare_safe_house() {
            return;
        }
        self.save_settings(env.changed);
        self.career.set_prelude(true);
        self.paused.set(false);
        if super::flow_arrival::is_due(&self.career) {
            return self.start_arrival(host, env);
        }
        self.open_safe_house(host, env);
    }
}

#[cfg(test)]
#[path = "flow_safehouse_tests.rs"]
mod tests;

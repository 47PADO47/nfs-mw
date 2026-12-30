//! The career's save commands: save, load, new and delete profiles (`MC_Main.fng`; `docs/specs/career-save-screens.md`).
//! Each one answers with a notice over the screen that asked, except a new career, which starts its prologue
//! (`flow_prologue.rs`).
//!
//! A load, a new career and a created alias need the career tables (`CareerData::cached`), which take seconds the first
//! time in a session. They are read on a thread (`SaveJob`) while the screen keeps running, and the command goes on from
//! `poll_save_job` once the tables are in; a second command of the three is ignored until then.

use std::sync::Arc;
use std::thread::JoinHandle;

use crate::settings::{Partial, Settings};
use anyhow::{Result, anyhow};
use nfsmw_career::settings::NewCareer;

use crate::app::Host;
use crate::career::{Career, CareerData, ProfileDir, Sources, player_options, ug2_bonus};
use crate::frontend::confirm::{Alert, AlertLogic};
use crate::frontend::ids::screen::DIALOG;
use crate::frontend::logic::{Command, Env, QuitTo};
use crate::i18n::Args;
use crate::ui::Text;

use super::Frontend;
use super::flow_prologue::FIRST_PROLOGUE_RACE;

/// The notice when there is no per-user folder to keep profiles in.
fn no_folder() -> Text {
    Text::key("dialogs-no-career-folder")
}

/// What a command does once the career tables are read.
enum Work {
    /// A load: the profile `alias` of these bytes. `top` is the screen that asked; it closes if it is still on top.
    Load { alias: String, bytes: Vec<u8>, top: Option<String> },
    /// A new career under `alias`, saved in `profiles` and played.
    New { alias: String, profiles: ProfileDir },
    /// The alias manager's Create: a new career under `alias`, saved in `profiles` and loaded.
    Create { alias: String, profiles: ProfileDir },
}

/// A career command waiting for the career tables, which a thread reads.
pub(super) struct SaveJob {
    tables: JoinHandle<Result<Arc<CareerData>>>,
    work: Work,
}

impl Frontend {
    /// Saves the loaded profile to its file.
    pub(super) fn career_save(&mut self, host: &mut Host, env: &mut Env) {
        let Some(profiles) = self.profiles.clone() else {
            return self.career_notice(no_folder(), host, env);
        };
        let Some((alias, bytes)) = self.career.with_loaded(|career| (career.alias.clone(), career.profile_bytes()))
        else {
            return self.career_notice(Text::key("dialogs-no-alias-to-save"), host, env);
        };
        let result = profiles.write(&alias, &bytes);
        if let Err(e) = &result {
            log::warn!("the career {alias} could not be saved: {e:#}");
        }
        let message = saved_message(&alias, &result);
        self.career_notice(message, host, env);
    }

    /// Loads the profile of `alias` as the player's profile (it is not played yet). The list closes and "Load complete." shows
    /// (the library's notice, `career-save-screens-2.md` section 9.5); from the list the game opened at the start the main menu
    /// follows it. A profile that fails the load checks is not loaded: its notice shows over the list, which stays.
    ///
    /// The profile file is read now; the career tables are read on a thread, and the load goes on in `career_loaded`.
    pub(super) fn career_load(&mut self, alias: &str, host: &mut Host, env: &mut Env) {
        if self.save_job.is_some() {
            return;
        }
        self.career.forfeit_wager();
        // This build's folder first, then the original game's, which is only read (`career/sources.rs`).
        let sources = Sources::with_own(self.profiles.clone());
        let bytes = match sources.read(alias) {
            Ok(bytes) => bytes,
            Err(e) => return self.load_failed(alias, &e, host, env),
        };
        if let Some(profiles) = &self.profiles
            && let Err(e) = player_options::import(profiles, alias, &bytes)
        {
            log::warn!("the options of {alias} were not taken over: {e:#}");
        }
        let top = self.screens.top().map(str::to_owned);
        self.start_save_job(Work::Load { alias: alias.to_owned(), bytes, top }, host, env);
    }

    /// The load of `alias` has its career, or the reason it has none.
    fn career_loaded(
        &mut self,
        alias: &str,
        loaded: Result<Career>,
        top: Option<String>,
        host: &mut Host,
        env: &mut Env,
    ) {
        let career = match loaded {
            Ok(career) => career,
            Err(e) => return self.load_failed(alias, &e, host, env),
        };
        log::info!("career: loaded {alias}");
        if let Some(profiles) = &self.profiles {
            profiles.back_up(alias);
        }
        self.parked_career_clock = None;
        self.career.load(career);
        // The screen that asked may have been left while the tables were read: only that one closes.
        if self.screens.top() == top.as_deref() {
            let commands = self.screens.pop(env);
            self.apply(commands, host, env);
        }
        let at_start = self.screens.top().is_none();
        let message = Text::key("dialogs-load-complete");
        let alert = match at_start {
            true => Alert::then(message, Command::QuitTo(QuitTo::Main)),
            false => Alert::new(message),
        };
        self.show_alert(alert, host, env);
    }

    fn load_failed(&mut self, alias: &str, e: &anyhow::Error, host: &mut Host, env: &mut Env) {
        log::warn!("the career {alias} could not be loaded: {e:#}");
        self.career_notice(loaded_failed(alias), host, env);
    }

    /// Makes a new career under `alias`, saves it and plays it: the world starts with the first prologue race (`16.1.0`) in
    /// the car it forces, and the chain of the prologue goes on from there (`flow_prologue.rs`).
    pub(super) fn career_new(&mut self, alias: &str, host: &mut Host, env: &mut Env) {
        if self.save_job.is_some() {
            return;
        }
        let Some(profiles) = self.profiles.clone() else {
            return self.career_notice(no_folder(), host, env);
        };
        self.start_save_job(Work::New { alias: alias.to_owned(), profiles }, host, env);
    }

    /// The new career of `alias` is made and saved, or the reason it is not: it is played.
    fn career_made(&mut self, alias: &str, made: Result<Career>, host: &mut Host, env: &mut Env) {
        let career = match made {
            Ok(career) => career,
            Err(e) => {
                log::warn!("the career {alias} could not be made: {e:#}");
                return self.career_notice(Text::key("dialogs-career-not-started"), host, env);
            }
        };
        log::info!("career: new career {alias}");
        crate::parity::career_trace::record("career_new", serde_json::json!({"alias": alias}));
        self.career.set(career);
        self.career_settings.forget();
        if self.start_at_first_car_lot(host, env) {
            return;
        }
        // The bonus was paid with the new career, or the option pays it now. Its notice comes before the prologue.
        let paid = self.career.with(|career| ug2_bonus::paid(career)).unwrap_or(false);
        if paid || self.pay_ug2_bonus(env) {
            return self.show_ug2_bonus(Some(Command::ResumeCareer), host, env);
        }
        self.start_career_race(FIRST_PROLOGUE_RACE, host, env);
    }

    /// The alias manager's Create: a new alias is made, saved and loaded, and the notice says so. It is not played: Career
    /// then Resume Career plays it.
    pub(super) fn alias_create(&mut self, alias: &str, host: &mut Host, env: &mut Env) {
        if self.save_job.is_some() {
            return;
        }
        let Some(profiles) = self.profiles.clone() else {
            return self.career_notice(no_folder(), host, env);
        };
        self.start_save_job(Work::Create { alias: alias.to_owned(), profiles }, host, env);
    }

    /// The alias of the alias manager is made and saved, or the reason it is not: it is loaded and the notice says so.
    fn alias_created(&mut self, alias: &str, made: Result<Career>, host: &mut Host, env: &mut Env) {
        let career = match made {
            Ok(career) => career,
            Err(e) => {
                log::warn!("the alias {alias} could not be made: {e:#}");
                return self.career_notice(Text::key("dialogs-alias-not-created"), host, env);
            }
        };
        log::info!("career: created the alias {alias}");
        self.parked_career_clock = None;
        let paid = ug2_bonus::paid(&career);
        self.career.load(career);
        self.career_notice(Text::Key("dialogs-alias-created", Args::new().with("alias", alias)), host, env);
        if paid {
            self.show_ug2_bonus(None, host, env);
        }
    }

    /// Deletes the profile of `alias`. The loaded profile is unloaded when it is the one deleted.
    pub(super) fn career_delete(&mut self, alias: &str, host: &mut Host, env: &mut Env) {
        let Some(profiles) = self.profiles.clone() else {
            return self.career_notice(no_folder(), host, env);
        };
        let result = profiles.remove(alias);
        if let Err(e) = &result {
            log::warn!("the career {alias} could not be deleted: {e:#}");
        }
        if result.is_ok() && self.career.with_loaded(|career| career.alias == alias).unwrap_or(false) {
            self.career.clear();
        }
        let message = deleted_message(alias, &result);
        self.career_notice(message, host, env);
    }

    /// Starts reading the career tables on a thread; `work` goes on when they are in (`poll_save_job`).
    fn start_save_job(&mut self, work: Work, host: &mut Host, env: &mut Env) {
        let dir = self.dir.clone();
        let spawned =
            std::thread::Builder::new().name("career-tables".to_owned()).spawn(move || CareerData::cached(&dir));
        match spawned {
            Ok(tables) => self.save_job = Some(SaveJob { tables, work }),
            Err(e) => {
                let tables = Err(anyhow!("the career tables could not be read: {e}"));
                self.finish_save_job(work, tables, host, env);
            }
        }
    }

    /// Goes on with the command waiting for the career tables once they are read. Called every frame of the menus.
    /// `true` while it is still waiting.
    pub(super) fn poll_save_job(&mut self, host: &mut Host, env: &mut Env) -> bool {
        let Some(job) = self.save_job.take() else { return false };
        if !job.tables.is_finished() {
            self.save_job = Some(job);
            return true;
        }
        let tables = job.tables.join().unwrap_or_else(|_| Err(anyhow!("the career tables thread panicked")));
        self.finish_save_job(job.work, tables, host, env);
        false
    }

    fn finish_save_job(&mut self, work: Work, tables: Result<Arc<CareerData>>, host: &mut Host, env: &mut Env) {
        match work {
            Work::Load { alias, bytes, top } => {
                let loaded = tables.and_then(|data| Career::from_profile_bytes(&alias, &bytes, data));
                self.career_loaded(&alias, loaded, top, host, env);
            }
            Work::New { alias, profiles } => {
                let made = tables.and_then(|data| new_saved(&alias, data, &profiles));
                self.career_made(&alias, made, host, env);
            }
            Work::Create { alias, profiles } => {
                let made = tables.and_then(|data| new_saved(&alias, data, &profiles));
                self.alias_created(&alias, made, host, env);
            }
        }
    }

    /// Pays the Underground 2 bonus to the career being played when the option asks for it and the career has not had it.
    /// `true` when it was paid; the career is saved with it at its next save.
    pub(super) fn pay_ug2_bonus(&mut self, env: &Env) -> bool {
        env.settings.ug2_bonus && self.career.with(ug2_bonus::pay).unwrap_or(false)
    }

    /// The original's notice that the bonus was paid, then `then`.
    pub(super) fn show_ug2_bonus(&mut self, then: Option<Command>, host: &mut Host, env: &mut Env) {
        let message = Text::Game(ug2_bonus::MESSAGE);
        let alert = match then {
            Some(command) => Alert::then(message, command),
            None => Alert::new(message),
        };
        self.show_alert(alert, host, env);
    }

    /// Shows `message` as a notice over the screen that is up.
    fn career_notice(&mut self, message: Text, host: &mut Host, env: &mut Env) {
        self.show_alert(Alert::new(message), host, env);
    }

    fn show_alert(&mut self, alert: Alert, host: &mut Host, env: &mut Env) {
        let commands = self.screens.open_with(DIALOG, Box::new(AlertLogic::new(alert)), false, env);
        self.apply(commands, host, env);
    }
}

/// Makes a new career under `alias` from the career tables and writes its profile at once, as `start.rs` does for a new
/// career.
fn new_saved(alias: &str, data: Arc<CareerData>, profiles: &ProfileDir) -> Result<Career> {
    let opts = NewCareer { ug2_bonus: ug2_bonus::due_to_new(profiles), ..NewCareer::default() };
    let mut career = Career::new(alias, data, &opts)?;
    profiles.write(alias, &career.profile_bytes())?;
    player_options::create(profiles, alias);
    Ok(career)
}

/// The notice after a save. A failure only says so; why goes to the log.
fn saved_message(alias: &str, result: &Result<()>) -> Text {
    match result {
        Ok(()) => Text::Key("dialogs-alias-saved", Args::new().with("alias", alias)),
        Err(_) => Text::key("dialogs-save-failed"),
    }
}

/// The notice after a delete. A failure only says so; why goes to the log.
fn deleted_message(alias: &str, result: &Result<()>) -> Text {
    match result {
        Ok(()) => Text::Key("dialogs-alias-deleted", Args::new().with("alias", alias)),
        Err(_) => Text::key("dialogs-delete-failed"),
    }
}

/// The notice when a profile could not be loaded (its checks refused it, or the tables could not be read). Why goes to
/// the log.
fn loaded_failed(alias: &str) -> Text {
    Text::Key("dialogs-load-failed", Args::new().with("alias", alias))
}

#[cfg(test)]
#[path = "flow_save_tests.rs"]
mod tests;

impl Frontend {
    pub(in crate::frontend) fn save_settings(&self, changed: &mut Partial) {
        if !self.save || *changed == Partial::default() {
            return;
        }
        match Settings::save(changed) {
            Ok(path) => {
                log::info!("settings saved to {}", path.display());
                *changed = Partial::default();
            }
            Err(e) => log::warn!("the settings could not be saved: {e:#}"),
        }
    }
}

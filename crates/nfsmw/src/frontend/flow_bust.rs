//! After the bust's ticket in a career (`docs/specs/busted-aftermath.md`): the impound notice, the career car select and
//! the actions it asks for. The payment itself is settled by the world (`scenes/world/career/bust.rs`); the front end
//! reads what it left on the car's record.

use nfsmw_career::economy::aftermath::{Payment, after_payment_of};

use super::*;
use crate::frontend::career_screens::car_select::{self, CarSelectAction, CareerCarSelectLogic};
use crate::frontend::confirm::{Alert, AlertLogic, Look as DialogLook};
use crate::frontend::ids::screen::{CAR_SELECT, DIALOG};
use crate::ui::Text;
use nfsmw_career::economy::aftermath::CarSelectEntry;

impl Frontend {
    /// Opens the bust's ticket when the world's bust sequence reaches it (free roam, driving). The ticket is up over the
    /// frozen game, as the pause menu is: the stage is `Paused`, so the screens take the pad and the mouse, and the world
    /// does not run until the payment resumes it.
    pub(in crate::frontend) fn poll_bust(&mut self, host: &mut Host, env: &mut Env) {
        if self.stage != Stage::Playing {
            return;
        }
        let Some(lines) = host.scene.take_bust_ticket() else { return };
        log::info!("busted: the ticket is up ({} infractions)", lines.len());
        self.latch = true;
        self.paused.set(true);
        self.stage = Stage::Paused;
        self.screens.set_in_game();
        let career_ticket = self.career.with(|career| Ticket::open_in_career(&lines, career));
        let ticket = career_ticket.unwrap_or(Ticket { lines, ..Ticket::default() });
        let commands = self.screens.open_with(INFRACTIONS, Box::new(InfractionsLogic::new(ticket)), true, env);
        self.apply(commands, host, env);
    }

    /// The payment on the ticket: the bust takes it (and the game goes on driving) or refuses it (the ticket stays).
    pub(super) fn pay_bust(&mut self, marker: bool, host: &mut Host, env: &mut Env) {
        if !host.scene.pay_bust(marker) {
            return;
        }
        log::info!("busted: paid with {}", if marker { "a marker" } else { "cash" });
        // In a career the ticket leads to the car select (`flow_bust.rs`); free roam without one drives on.
        if self.career.is_active() {
            return self.bust_paid(marker, host, env);
        }
        self.resume();
    }

    /// The bust's payment was taken in a career: the notice first when the car was impounded (closing it opens the car
    /// select with the impounded animation), else the car select at once. Resume Free Roam rebuilds the world with the
    /// selected car after the safe house menu.
    pub(super) fn bust_paid(&mut self, marker: bool, host: &mut Host, env: &mut Env) {
        let payment = if marker { Payment::Marker } else { Payment::Cash };
        let after = self
            .career
            .with(|career| after_payment_of(payment, career.stable.career_for_handle(career.settings.car_handle)))
            .unwrap_or_else(|| after_payment_of(payment, None));
        let Some(notice) = after.notice else {
            return self.open_career_car_select(after.entry, host, env);
        };
        let text = Text::Game(blackbox_text::label_hash(notice.label()));
        let then = Command::CareerCar(CarSelectAction::Open(after.entry));
        let alert =
            Alert { on_close: Some(Box::new(then)), ..Alert::looking(DialogLook::Attention, text).answered_ok() };
        let commands = self.screens.open_with(DIALOG, Box::new(AlertLogic::new(alert)), false, env);
        self.apply(commands, host, env);
    }

    /// Opens career car selection in the safe house, replacing the ticket or safe house menu.
    pub(super) fn open_career_car_select(&mut self, entry: CarSelectEntry, host: &mut Host, env: &mut Env) {
        self.latch = true;
        self.paused.set(true);
        self.career.set_prelude(true);
        self.show_backdrop(host);
        self.stage = Stage::Menus;
        // Leaving for the free roam it leads to is a roaming start: the autosave asks for it (`leave_safe_house`).
        self.in_safe_house = true;
        let logic = Box::new(CareerCarSelectLogic::new(entry));
        let commands = self.screens.open_with(CAR_SELECT, logic, true, env);
        self.sync_backdrop(host);
        self.apply(commands, host, env);
    }

    /// Carries out what the career car select asked for. A refusal is shown in a notice.
    pub(super) fn career_car_action(&mut self, action: CarSelectAction, host: &mut Host, env: &mut Env) {
        let refused = match action {
            CarSelectAction::Open(entry) => return self.open_career_car_select(entry, host, env),
            CarSelectAction::Release { handle, marker } => {
                self.career.with(|career| car_select::release(career, handle, marker))
            }
            CarSelectAction::UseStrikeMarker { handle } => {
                self.career.with(|career| car_select::use_strike_marker(career, handle))
            }
        };
        let Some(Err(text)) = refused else { return };
        let alert = Alert::looking(DialogLook::Attention, text);
        let commands = self.screens.open_with(DIALOG, Box::new(AlertLogic::new(alert)), false, env);
        self.apply(commands, host, env);
    }
}

#[cfg(test)]
#[path = "flow_career_car_tests.rs"]
mod tests;

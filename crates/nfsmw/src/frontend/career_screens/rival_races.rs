//! The rival's races over the frozen game (`InGameRivalChallenge.fng`): between two races against a rival, and at the
//! rival's start point on the road. The races already won are crossed out. Spec: `docs/specs/career-rival-races.md`.

use blackbox_feng::ids::PAD_BACK;
use blackbox_feng::runtime::pad;
use nfsmw_career::blacklist::{Blacklist, FINAL_RACE_EVENT};

use super::blacklist::{legs, media};
use super::{RIVAL_OPENED_PLAIN, post_opening};
use crate::frontend::logic::{Command, Cx, Footer, ListScreen, Pick, ScreenLogic};
use crate::ui::UiAssets;
use crate::ui::theme::MenuList;
use crate::viewer::RaceAnswer;

/// Posted when the page opens between two races: only Continue is left of the buttons.
const BETWEEN_RACES: u32 = 0x3429_7cb0;

/// Where the page is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// After the photo of a won race, with races left: Continue goes on with the next one, and there is no way back.
    BetweenRaces,
    /// At the start point: Accept starts the rival's races, Back goes on driving.
    StartPoint,
}

/// The page of the rival of `bin`.
pub struct RivalRaces {
    pub bin: u8,
    pub place: Place,
    /// Whether the look in use draws the page itself (`ListScreen::RivalRaces`).
    listed: bool,
}

/// The rival whose page follows the photo of the boss race `event`, just won.
pub fn after_win(blacklist: &Blacklist, event: &str) -> Option<u8> {
    (1..=15).find_map(|number| {
        let record = blacklist.bin(number)?;
        show_after_photo(number, &record.def.rival_events, &record.rival_races_won, event).then_some(number)
    })
}

/// The first rival counts the pursuit as one remaining event on the first clear.
/// On a completed replay even that event has credit, so the page returns after the last duel.
fn show_after_photo(bin: u8, events: &[String], won: &[String], event: &str) -> bool {
    if event == FINAL_RACE_EVENT || !events.iter().any(|id| id == event) {
        return false;
    }
    let left = events.iter().filter(|id| *id != event && !won.contains(id)).count();
    left != usize::from(bin == 1)
}

impl RivalRaces {
    pub fn new(bin: u8, place: Place) -> Self {
        Self { bin, place, listed: false }
    }

    fn accept(&self) -> Command {
        match self.place {
            Place::BetweenRaces => Command::RaceAnswer(RaceAnswer::Exit),
            Place::StartPoint => Command::ChallengeRival { bin: self.bin },
        }
    }
}

impl ScreenLogic for RivalRaces {
    fn footer(&self) -> Footer {
        match self.place {
            Place::BetweenRaces => Footer::RivalResult,
            Place::StartPoint => Footer::BackAccept,
        }
    }

    fn start(&mut self, cx: &mut Cx) {
        self.listed = cx.screen_list_look(ListScreen::RivalRaces);
        let opened = match self.place {
            Place::BetweenRaces => BETWEEN_RACES,
            Place::StartPoint => RIVAL_OPENED_PLAIN,
        };
        post_opening(cx, &[opened]);
        media::bind_in_game(cx, self.bin);
        legs::bind(cx, self.bin, false);
    }

    fn tick(&mut self, cx: &mut Cx, _dt: f32) {
        self.listed = cx.screen_list_look(ListScreen::RivalRaces);
    }

    fn vertical(&self) -> bool {
        self.listed
    }

    fn list(&self, assets: &UiAssets) -> Option<MenuList> {
        self.listed.then(|| super::rival_card::races_page(assets, self.bin, false, false))
    }

    /// The races are not a choice: a press on one is the page's button.
    fn pick_row(&mut self, cx: &mut Cx, _row: usize, pick: Pick) {
        if matches!(pick, Pick::Press(..)) {
            cx.press_sound(|cx| cx.send(self.accept()));
        }
    }

    fn pad_pressed(&mut self, cx: &mut Cx, bits: u32) {
        if bits & pad::ACCEPT != 0 {
            cx.press_sound(|cx| cx.send(self.accept()));
        }
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        if message == PAD_BACK && self.place == Place::StartPoint {
            cx.send(Command::Resume);
        }
    }
}

#[cfg(test)]
#[path = "rival_races_tests.rs"]
mod tests;

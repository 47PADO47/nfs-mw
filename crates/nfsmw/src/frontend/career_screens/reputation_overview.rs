//! The Blacklist page of the safe house in the Original look (`SafeHouseReputationOverview.fng`;
//! `docs/specs/career-reputation-overview.md` has the addresses of the original's handlers).
//!
//! It shows one rival: the rank and alias, the portrait, the challenge text and the rival panel (races won,
//! milestones done and bounty against the rival's three requirements, a tick per requirement met), the Challenge
//! Rival button, the DEFEATED stamp and the bounty and cash ticker. Up and Down step the rival between the career's
//! own rival and rival 15, wrapping; Left and Right pick one of four sheets (race events, milestones, bounty, bio),
//! Accept opens it; key 2 (`PAD_BUTTON4`) opens the rival challenge when the button is on; Back leaves for the safe
//! house menu. The rules are pure functions below, tested in `reputation_overview_tests.rs`.

use blackbox_feng::ids::{PAD_BACK, PAD_DOWN, PAD_LEFT, PAD_LTRIGGER, PAD_RIGHT, PAD_RTRIGGER, PAD_UP};
use blackbox_feng::runtime::pad;
use blackbox_feng::{ObjectRef, fe_hash_upper};
use blackbox_text::label_hash;
use glam::Vec2;

mod model;
pub use model::*;
use nfsmw_career::settings::{FIRST_RIVAL_STAGE, Flags};

use super::blacklist::{career_rows, current_bin, rank_title, rival_key};
use super::{RIVAL_LIST_READY, safehouse_menu::money_text};
use crate::career::CareerHandle;
use crate::frontend::disabled;
use crate::frontend::icon_strip::Hit;
use crate::frontend::ids::{EXIT_STARTED, screen};
use crate::frontend::logic::{Args, Command, Cx, Footer, ListScreen, Pick, Plain, ScreenLogic};
use crate::settings::UiStyle;
use crate::ui::theme::MenuList;
use crate::ui::{Text, UiAssets};

/// Objects of the package by name hash. The title, alias, challenge text and ticker lines are groups whose strings get
/// the text; the numbers of the panel are strings.
const TITLE: u32 = 0x2426_57CE;
const ALIAS: u32 = 0x7ac3_d0c9;
const CHALLENGE_TEXT: u32 = 0x79cf_0442;
const PORTRAIT: u32 = 0xc1f6_2308;
const GRAFFITI: u32 = 0xf5a2_a087;
const STAMP: u32 = 0x34d4_433b;
const BUTTON_GROUP: u32 = 0x55f6_aa1a;
const STEPPER_UP: u32 = 0x47b2_2fca;
const STEPPER_DOWN: u32 = 0x72ad_598c;
const OPTION_TITLE: u32 = 0x5e7b_09c9;
/// What a click on the option takes: its icon, its plate and its title.
const OPTION_PARTS: [u32; 3] = [0xb046_69e3, 0xb39a_7599, 0x0c07_934e];
const ARROW_LEFT: u32 = 0x3df3_9a82;
const ARROW_RIGHT: u32 = 0xfcd5_b255;
const TICKER_BOUNTY: u32 = 0xb514_e2d8;
const TICKER_CASH: u32 = 0xf91a_59f6;
/// The "current" column of the panel: races won, milestones done, the stable's bounty.
const NOW: [u32; 3] = [0x15d8_0973, 0xd802_fba8, 0x322b_18f9];
/// The "target" column: the rival's requirements, in the same order.
const NEED: [u32; 3] = [0xde7a_d199, 0x7242_962e, 0x055c_6e5f];
/// The tick beside each row.
const TICKS: [u32; 3] = [0x4c3b_1536, 0x4c3b_1537, 0x4c3b_1538];

/// The scripts: a tick that shows and one that hides, and the portrait's slide for a step up and a step down.
const TICK_SHOWN: u32 = 0xE636_1F46;
const TICK_HIDDEN: u32 = 0x0016_A259;
const PORTRAIT_UP: u32 = 0x9E5E_6B5F;
const PORTRAIT_DOWN: u32 = 0xAF9D_73F2;

/// Labels: the ticker's "Bounty:" and "Cash:".
const LABEL_BOUNTY: u32 = 0xCE6B_99B1;
const LABEL_CASH: u32 = 0x073B_79E0;

/// The page opened at `bin` (the screens it opened come back here).
pub fn open(cx: &mut Cx, bin: u8, from: Args) {
    let args = Args { overview_sheet: from.overview_sheet, ..super::blacklist::carry(from, bin, false) };
    cx.send(Command::Switch(package(args.pause).to_string(), args));
}

pub(in crate::frontend) fn package(in_game: bool) -> &'static str {
    match in_game {
        true => screen::IN_GAME_REPUTATION_OVERVIEW,
        false => screen::SAFE_HOUSE_REPUTATION_OVERVIEW,
    }
}

/// The object named `name` and everything inside it.
fn parts(cx: &Cx, name: u32) -> Vec<ObjectRef> {
    let (Some(root), Some(def)) = (cx.object(name), cx.rt.package(cx.package)) else { return Vec::new() };
    let root_guid = def.objects[root.index].guid;
    let inside = |index: usize| {
        let mut at = Some(def.objects[index].guid);
        while let Some(guid) = at {
            if guid == root_guid {
                return true;
            }
            at = cx.rt.find_guid(cx.package, guid).and_then(|o| def.objects[o.index].parent);
        }
        false
    };
    (0..def.objects.len())
        .filter(|&index| inside(index))
        .map(|index| ObjectRef { package: cx.package, index })
        .collect()
}

/// Whether a shown part of the object named `name` lies under `point`.
pub(super) fn hit(cx: &Cx, name: u32, point: Vec2) -> bool {
    cx.rt.object_at(&parts(cx, name), point).is_some()
}

struct Overview {
    shown: u8,
    low: u8,
    /// The rival the page was opened for, or 0 for the career's own.
    asked: u8,
    sheet: usize,
    /// What the page was opened with, for the menu it goes back to and the screens it opens.
    args: Args,
    /// The Blacklist is a list (`ListScreen::Blacklist`): the page is driven as a list and `cursor` is the entry on it.
    vertical: bool,
    /// The rows of that list have the pictures of the package's icon row.
    pictured: bool,
    challenge_available: bool,
    cursor: usize,
    row: Row,
}

#[path = "reputation_overview_row.rs"]
mod row;
use row::Row;

#[path = "reputation_overview_page.rs"]
mod page;
use crate::ui::theme::custom::menu::tabs::FIRST_TAB;

#[cfg(test)]
#[path = "reputation_return_tests.rs"]
mod return_tests;

/// The logic of `name` (lower case) when it is the overview.
pub fn make(name: &str, args: Args) -> Option<Box<dyn ScreenLogic>> {
    if ![package(false), package(true)].iter().any(|file| file.eq_ignore_ascii_case(name)) {
        return None;
    }
    // Outside a career there is no Blacklist to show.
    if current_bin().is_none() {
        return Some(Box::new(Plain));
    }
    Some(Box::new(Overview {
        shown: FIRST_RIVAL_STAGE,
        low: FIRST_RIVAL_STAGE,
        asked: args.rival,
        sheet: args.overview_sheet.min(SHEETS.len() - 1),
        args: Args { pause: args.pause || package(true).eq_ignore_ascii_case(name), overview_sheet: 0, ..args },
        vertical: false,
        pictured: false,
        challenge_available: false,
        cursor: args.overview_sheet.min(SHEETS.len() - 1),
        row: Row::default(),
    }))
}

/// A game text, empty when missing.
fn text_of(label: u32) -> String {
    Text::Game(label).resolve().unwrap_or_default()
}

impl Overview {
    /// Asks the look in use whether it draws the page as a list, whose way to the next rival the package has no answer for.
    fn ask_look(&mut self, cx: &mut Cx) {
        self.vertical = cx.screen_list_look(ListScreen::Blacklist);
        self.pictured = self.vertical && cx.settings.ui_style == UiStyle::Custom;
        cx.rt.set_host_directions(cx.package, self.vertical);
    }

    /// The last rival the page can be turned to. A list look opens it from the list of all the rivals, so it has a page
    /// for the ones still to come too, with everything on it locked.
    fn lowest_offered(&self) -> u8 {
        let completed = || CareerHandle::shared().with(|c| c.settings.flags.contains(Flags::CAREER_COMPLETE));
        let rematches = || crate::modding::content::career_mods::active().rematches && completed().unwrap_or(false);
        if self.vertical || rematches() {
            return 1;
        }
        lowest(current_bin().unwrap_or(FIRST_RIVAL_STAGE))
    }

    fn fill_rival(&self, cx: &mut Cx) {
        if let Some(title) = rank_title(self.shown) {
            cx.text_group(TITLE, &title);
        }
        cx.label_group(ALIAS, label_hash(&rival_key(self.shown, "AKA")));
        cx.label_group(CHALLENGE_TEXT, label_hash(&rival_key(self.shown, "CHALLENGE")));
        let variant = if self.args.pause { "_IG" } else { "" };
        let picture = |suffix: &str| fe_hash_upper(&format!("RIVAL_{:02}{variant}{suffix}", self.shown));
        for (name, texture) in [(PORTRAIT, picture("")), (GRAFFITI, picture("_GRAF"))] {
            if let Some(o) = cx.object(name) {
                cx.rt.set_texture(o, texture);
            }
        }
    }

    fn fill_panel(&mut self, cx: &mut Cx) {
        let Some(panel) = read(self.shown) else { return };
        let rows = [panel.races, panel.challenges, panel.bounty];
        for (i, row) in rows.iter().enumerate() {
            let money = i == 2;
            let (have, need) = if money {
                (money_text(row.have), money_text(u64::from(row.need)))
            } else {
                (row.have.to_string(), row.need.to_string())
            };
            cx.text_object(NOW[i], &have);
            cx.text_object(NEED[i], &need);
            cx.script(TICKS[i], if row.met() { TICK_SHOWN } else { TICK_HIDDEN });
        }
        cx.hide(STAMP, panel.button != Button::Hidden);
        // The button and the panel rows share their place: the package hides the rows when the button is on.
        self.challenge_available = panel.button == Button::On;
        cx.hide(BUTTON_GROUP, !self.challenge_available);
        if panel.button == Button::Hidden {
            cx.rt.post_to_package(cx.package, RIVAL_LIST_READY);
        }
        let message = match panel.button {
            Button::Hidden => None,
            Button::On => Some("RIVAL_CHALLENGE_ACTIVATED"),
            Button::Off => Some("RIVAL_CHALLENGE_DEACTIVATED"),
        };
        if let Some(message) = message {
            cx.rt.post_to_package(cx.package, fe_hash_upper(message));
        }
        let bounty = format!("{} {}", text_of(LABEL_BOUNTY), money_text(panel.bounty.have));
        let cash = format!("{} {}", text_of(LABEL_CASH), money_text(u64::from(panel.cash)));
        cx.text_group(TICKER_BOUNTY, &bounty);
        cx.text_group(TICKER_CASH, &cash);
    }

    fn fill_sheet(&mut self, cx: &mut Cx) {
        if !self.vertical {
            self.row.select(cx, self.sheet);
        }
        let sheet = SHEETS[self.sheet];
        let Some(title) = cx.object(OPTION_TITLE) else { return };
        cx.label(title, sheet.label());
        cx.rt.set_alpha(title, if sheet.screen().is_some() { 255 } else { disabled::TEXT_ALPHA });
        cx.hide(ARROW_LEFT, self.sheet == 0);
        cx.hide(ARROW_RIGHT, self.sheet + 1 == SHEETS.len());
    }

    /// The Remastered list's entries of the shown rival.
    fn list_entries(&self) -> Vec<(Entry, bool)> {
        entries(read(self.shown).map_or(Button::Hidden, |panel| panel.button))
    }

    /// Does what the entry under the cursor is: opens its sheet, or starts the challenge.
    fn activate(&self, cx: &mut Cx) {
        let Some((entry, enabled)) = self.list_entries().get(self.cursor).copied() else { return };
        if !enabled {
            return;
        }
        match entry {
            Entry::Sheet(sheet) => {
                let Some(name) = sheet.in_context(self.args.pause) else { return };
                let selected = SHEETS.iter().position(|&candidate| candidate == sheet).unwrap_or(0);
                let args = Args { overview_sheet: selected, ..super::blacklist::carry(self.args, self.shown, true) };
                cx.send(Command::Switch(name.to_string(), args));
            }
            Entry::Challenge => cx.send(Command::ChallengeRival { bin: self.shown }),
        }
    }

    fn back(&self, cx: &mut Cx) {
        // The Remastered look goes back to the list of rivals, the Original to the menu it came from.
        if self.vertical {
            let args = super::blacklist::carry(self.args, self.shown, false);
            return cx.send(Command::Switch(screen::SAFE_HOUSE_RIVAL_CHALLENGE.to_string(), args));
        }
        cx.send(super::blacklist::home(self.args));
    }

    fn step_rival(&mut self, cx: &mut Cx, up: bool) {
        let next = step(self.shown, self.low, up);
        if next == self.shown {
            return;
        }
        self.shown = next;
        cx.script(PORTRAIT, if up { PORTRAIT_UP } else { PORTRAIT_DOWN });
        self.fill_rival(cx);
        self.fill_panel(cx);
        self.keep_cursor();
    }

    /// Steps with the sound of a direction, for a way to step that the package has no sound for.
    fn step_rival_aloud(&mut self, cx: &mut Cx, up: bool) {
        let before = self.shown;
        self.step_rival(cx, up);
        if before != self.shown {
            crate::audio::menu::request(if up { PAD_UP } else { PAD_DOWN });
        }
    }

    /// A beaten rival has no challenge to stand on.
    fn keep_cursor(&mut self) {
        self.cursor = self.cursor.min(self.list_entries().len().saturating_sub(1));
    }

    fn step_sheet(&mut self, cx: &mut Cx, right: bool) {
        let next = if right { (self.sheet + 1).min(SHEETS.len() - 1) } else { self.sheet.saturating_sub(1) };
        self.sheet = next;
        self.fill_sheet(cx);
    }

    fn accept(&self, cx: &mut Cx) {
        let Some(name) = SHEETS[self.sheet].in_context(self.args.pause) else { return };
        let args = Args { overview_sheet: self.sheet, ..super::blacklist::carry(self.args, self.shown, true) };
        cx.send(Command::Switch(name.to_string(), args));
    }

    /// Key 2 opens the rival challenge at the shown rival, while its button is on.
    fn challenge(&self, cx: &mut Cx) {
        let Some(panel) = read(self.shown) else { return };
        if panel.button != Button::On {
            return;
        }
        let args = super::blacklist::carry(self.args, self.shown, true);
        cx.send(Command::Switch(screen::SAFE_HOUSE_RIVAL_CHALLENGE.to_string(), args));
    }
}

impl ScreenLogic for Overview {
    fn sound_trigger(
        &mut self,
        _: &blackbox_feng::Runtime,
        _: blackbox_feng::PackageId,
        message: u32,
        cue: Option<i32>,
    ) -> Option<i32> {
        if super::super::sound_rules::accept(message)
            && read(self.shown).is_some_and(|panel| panel.button == Button::Hidden)
        {
            return None;
        }
        cue
    }

    fn start(&mut self, cx: &mut Cx) {
        self.ask_look(cx);
        self.row.start(cx, self.sheet);
        self.low = self.lowest_offered();
        self.shown = first_shown(self.asked, self.low);
        // Nothing to step through while the career is at rival 15.
        let single = self.low == FIRST_RIVAL_STAGE;
        cx.hide(STEPPER_UP, single);
        cx.hide(STEPPER_DOWN, single);
        self.fill_rival(cx);
        self.fill_panel(cx);
        self.fill_sheet(cx);
    }

    fn tick(&mut self, cx: &mut Cx, dt: f32) {
        self.ask_look(cx);
        // Back starts a package fade that clears the root's hidden bit. Keep a locked challenge hidden through exit.
        cx.hide(BUTTON_GROUP, !self.challenge_available);
        if self.challenge_available {
            // The authored pulse fades the label almost to black. Keep the action readable.
            if let Some(label) = cx.guid(0x000f_6582) {
                cx.rt.set_alpha(label, 255);
            }
        }
        if !self.vertical {
            self.row.tick(cx, dt);
        }
    }

    fn footer(&self) -> Footer {
        if self.challenge_available {
            return Footer::RivalReady;
        }
        if self.vertical {
            return Footer::Standard;
        }
        Footer::BackAccept
    }

    fn vertical(&self) -> bool {
        self.vertical
    }

    /// Up and Down step the Remastered list as Left and Right step the sheets of the Original page.
    fn rotate_pad(&self) -> bool {
        self.vertical
    }

    fn list(&self, assets: &UiAssets) -> Option<MenuList> {
        self.vertical.then(|| self.page(assets))
    }

    /// Left and right go to the next rival, as Up and Down do on the package's page.
    fn sideways_filters(&self) -> bool {
        self.vertical
    }

    fn pick_row(&mut self, cx: &mut Cx, row: usize, pick: Pick) {
        if row >= FIRST_TAB {
            return self.pick_rival(cx, row - FIRST_TAB, pick);
        }
        if row >= self.list_entries().len() {
            return;
        }
        self.cursor = row;
        if matches!(pick, Pick::Press(..)) {
            self.activate(cx);
        }
    }

    // The page has no focused button to answer an accept, so the pad press is the accept.
    fn pad_pressed(&mut self, cx: &mut Cx, bits: u32) {
        if bits & (pad::BUTTON0 << 4) != 0 && self.challenge_available {
            return cx.press_sound(|cx| self.challenge(cx));
        }
        if bits & pad::ACCEPT == 0 {
            return;
        }
        cx.press_sound(|cx| {
            if self.vertical {
                return self.activate(cx);
            }
            self.accept(cx);
        });
    }

    // The mouse takes the screen's own buttons: the two chevrons, the two arrows, the option and the challenge button
    // (the footer's Back and Accept are taken by the front end).
    fn click(&mut self, cx: &mut Cx, point: Vec2) -> bool {
        if !self.vertical
            && let Some(hit) = self.row.hit(cx, point)
        {
            // A book end is the row's too: the click must not fall through to the page behind it.
            if let Hit::Icon(sheet) = hit {
                self.sheet = sheet;
                self.fill_sheet(cx);
                cx.press_sound(|cx| self.accept(cx));
            }
            return true;
        }
        if hit(cx, STEPPER_UP, point) {
            self.step_rival_aloud(cx, true);
            return true;
        }
        if hit(cx, STEPPER_DOWN, point) {
            self.step_rival_aloud(cx, false);
            return true;
        }
        if hit(cx, ARROW_LEFT, point) {
            let before = self.sheet;
            self.step_sheet(cx, false);
            if before != self.sheet {
                crate::audio::menu::request(PAD_LEFT);
            }
            return true;
        }
        if hit(cx, ARROW_RIGHT, point) {
            let before = self.sheet;
            self.step_sheet(cx, true);
            if before != self.sheet {
                crate::audio::menu::request(PAD_RIGHT);
            }
            return true;
        }
        if hit(cx, BUTTON_GROUP, point) {
            cx.press_sound(|cx| self.challenge(cx));
            return true;
        }
        if OPTION_PARTS.iter().any(|&part| hit(cx, part, point)) {
            cx.press_sound(|cx| self.accept(cx));
            return true;
        }
        false
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        match message {
            PAD_LEFT | PAD_RIGHT if self.vertical => {
                let last = self.list_entries().len().saturating_sub(1);
                self.cursor = match message == PAD_RIGHT {
                    true => (self.cursor + 1).min(last),
                    false => self.cursor.saturating_sub(1),
                };
            }
            PAD_LTRIGGER if self.vertical => self.step_rival_aloud(cx, true),
            PAD_RTRIGGER if self.vertical => self.step_rival_aloud(cx, false),
            PAD_UP => self.step_rival(cx, true),
            PAD_DOWN => self.step_rival(cx, false),
            PAD_LEFT => self.step_sheet(cx, false),
            PAD_RIGHT => self.step_sheet(cx, true),
            EXIT_STARTED => self.row.leave(),
            PAD_BACK => self.back(cx),
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "reputation_overview_tests.rs"]
mod tests;

//! The Blacklist screens (`docs/specs/career-safehouse-2.md`, `career-blacklist.md` sections 3 and 5.4, `career-text.md`
//! sections 1 and 2).
//!
//! `SafeHouseRivalChallenge.fng` walks the 15 rivals with Left and Right, from rival 15 down to rival 1, and shows each
//! one's state, name, bounty and requirements. Its challenge button, when it is on, leaves for the world, which starts the
//! rival's first boss race (`flow_rival.rs`). Back, and Continue, leave for
//! the safe house menu, or for the region unlock screen when the stage byte is one that unlocks a region (8 and 12,
//! `career-regions.md` section 7.1).
//!
//! `SafeHouseRivalBio.fng` shows the rival of the current bin: name, alias, car, strength and bio. Accept and Back leave
//! for the safe house menu.
//!
//! Object names are the FEng name hashes of the install's packages (`nfsmw dump-screen`); the text is looked up by the
//! label hashes of `career-text.md`. The pure parts (the rows, the stepper, the leave target) are in this file's helpers
//! and tested in `blacklist_tests.rs`.

use blackbox_feng::fe_hash_upper;
use blackbox_feng::ids::{PAD_ACCEPT, PAD_BACK, PAD_LEFT, PAD_RIGHT};
use blackbox_feng::runtime::pad;
use blackbox_text::label_hash;
use nfsmw_career::blacklist::{BinRecord, BinState, Blacklist, Counters, rival_gate_open};
use nfsmw_career::settings::{FIRST_RIVAL_STAGE, Flags};

use super::{RIVAL_CONTENT_START, RIVAL_LIST_READY, RIVAL_OPENED_CAREER, RIVAL_OPENED_PLAIN, post_opening};
use crate::career::CareerHandle;
use crate::frontend::blackboard::{Line, State};
use crate::frontend::disabled;
use crate::frontend::ids::screen;
use crate::frontend::logic::{Args, Command, Cx, Footer, ListScreen, Pick, ScreenLogic};
use crate::i18n::fmt::grouped;
use crate::ui::theme::{DEFAULT_ASPECT, MenuEntry, MenuList, MenuStyle, MenuValue, RivalInfo, RivalStatus};
use crate::ui::{Text, UiAssets};

#[path = "blacklist_bio.rs"]
mod bio;
use bio::BioLogic;

#[path = "blacklist_legs.rs"]
pub(super) mod legs;
#[path = "blacklist_media.rs"]
pub(super) mod media;

/// Objects of `SafeHouseRivalChallenge.fng` by name hash. The title group holds the rank ("blacklist %d"), the name group
/// the rival's name, the bounty group the bounty needed, and the defeated group the stamp of a beaten rival.
const CHALLENGE_TITLE: u32 = 0x2426_57CE;
const CHALLENGE_NAME: u32 = 0xb514_e2d8;
const CHALLENGE_BOUNTY: u32 = 0xf91a_59f6;
const CHALLENGE_DEFEATED: u32 = 0x34d4_433b;
/// The challenge button's holder (it takes the focus and sends the press) and its text, by GUID. The holder sends the
/// accept message to the game when it is pressed, the same message as Continue.
const CHALLENGE_HOLDER: u32 = 0x0011_6220;
const CHALLENGE_TEXT: u32 = 0x0011_6221;

/// The text key of one rival, `BLACKLIST_RIVAL_<NN>_<SUFFIX>` with the bin number in two digits (`career-text.md`
/// section 1).
pub fn rival_key(bin: u8, suffix: &str) -> String {
    format!("BLACKLIST_RIVAL_{bin:02}_{suffix}")
}

/// Where a rival is in the walk down the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RivalState {
    /// Not entered, or entered with the gate closed.
    Locked,
    /// The gate is open: the boss races are unlocked and the rival can be challenged.
    Unlocked,
    /// Every boss race is won.
    Beaten,
}

/// The rival summary. The challenge legs come from the selected bin separately.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RivalRow {
    /// The bin number, which is the rival's rank (15 is the first rival, 1 the last).
    pub bin: u8,
    pub state: RivalState,
    /// Whether the three requirements of the gate are met now (`career-blacklist.md` section 3.1).
    pub gate_open: bool,
    /// Races won and challenges passed so far.
    pub counters: Counters,
    pub races_needed: u32,
    pub challenges_needed: u32,
    pub bounty_needed: u32,
    /// Whether the challenge button is on (`career-blacklist.md` section 3.3).
    pub button_active: bool,
}

/// One row per rival, from rival 15 down to rival 1.
pub fn rival_rows(blacklist: &Blacklist, flags: Flags) -> Vec<RivalRow> {
    (1..=FIRST_RIVAL_STAGE).rev().filter_map(|bin| rival_row(blacklist, bin, flags)).collect()
}

fn rival_row(blacklist: &Blacklist, bin: u8, flags: Flags) -> Option<RivalRow> {
    let record = blacklist.bin(bin)?;
    let counters = record.counters();
    Some(RivalRow {
        bin,
        state: state_of(record),
        gate_open: rival_gate_open(&record.def, counters, blacklist.bounty()),
        counters,
        races_needed: record.def.races_needed,
        challenges_needed: record.def.challenges_needed,
        bounty_needed: record.def.bounty_needed,
        button_active: blacklist.rival_challenge_active(bin, flags, boss_race_open(record)),
    })
}

fn state_of(record: &BinRecord) -> RivalState {
    match record.state {
        Some(BinState::RivalUnlocked) => RivalState::Unlocked,
        Some(BinState::Done) => RivalState::Beaten,
        Some(BinState::RivalLocked) | None => RivalState::Locked,
    }
}

/// True while the rival is unlocked and some boss race of it is not yet won.
fn boss_race_open(record: &BinRecord) -> bool {
    record.state == Some(BinState::RivalUnlocked) && record.rival_races_won.len() < record.def.rival_events.len()
}

/// The bin the stepper starts at: the current bin, clamped to the rivals (bin 16 is the prologue, before rival 15).
pub fn start_bin(current: u8) -> u8 {
    current.clamp(1, FIRST_RIVAL_STAGE)
}

/// One step of the stepper. Right goes to the next rival down the list (the lower bin), Left back up to the earlier
/// one. The walk stops at rival 15 and at rival 1.
pub fn step_bin(selected: u8, right: bool) -> u8 {
    let selected = selected.clamp(1, FIRST_RIVAL_STAGE);
    if right {
        return selected.saturating_sub(1).max(1);
    }
    (selected + 1).min(FIRST_RIVAL_STAGE)
}

/// The screen that follows leaving the rival challenge screen: the safe house menu. The region unlock screen is not
/// shown from here: the world asks for it once, when the stage reaches 12 or 8 (`CareerRequest::RegionUnlock`), so
/// leaving the stepper again at those stages does not repeat it (`career-regions.md` open question 5).
pub fn leave_screen(_stage: u8) -> &'static str {
    screen::MAIN_MENU_SUB
}

/// The current bin of the career, or `None` without a career.
pub(super) fn current_bin() -> Option<u8> {
    CareerHandle::shared().with(|career| career.blacklist.current_bin())
}

/// The rows of the career's Blacklist, or nothing without a career.
pub(super) fn career_rows() -> Vec<RivalRow> {
    CareerHandle::shared().with(|career| rival_rows(&career.blacklist, career.settings.flags)).unwrap_or_default()
}

/// The career's Blacklist as it is chalked on the safe house's wall (`frontend/blackboard`), 1 first; nothing without a
/// career or without the rivals' names.
pub fn board_lines() -> Option<Vec<Line>> {
    let current = current_bin()?;
    let mut rows = career_rows();
    rows.sort_by_key(|row| row.bin);
    let lines: Vec<Line> = rows.iter().filter_map(|row| board_line(row, current)).collect();
    (!lines.is_empty()).then_some(lines)
}

/// One rival's line: the name, the street name in quotes and the car.
fn board_line(row: &RivalRow, current: u8) -> Option<Line> {
    let text = |suffix| Some(game_text(&rival_key(row.bin, suffix)).trim().to_owned()).filter(|text| !text.is_empty());
    let name = text("NAME")?;
    let alias = text("AKA").map(|aka| format!(" \"{}\"", aka.trim_matches(['"', '\'', '“', '”']).to_uppercase()));
    let car = text("CAR").map(|car| format!(" - {car}"));
    let state = match row.state {
        RivalState::Beaten => State::Beaten,
        _ if row.bin == current => State::Next,
        _ => State::Waiting,
    };
    Some(Line { rank: row.bin, text: [name, alias.unwrap_or_default(), car.unwrap_or_default()].concat(), state })
}

/// The rank title ("blacklist %d") with the bin number.
pub(super) fn rank_title(bin: u8) -> Option<String> {
    let text = Text::Game(label_hash("TITLE_BLACKLIST_NUMBER")).resolve()?;
    Some(blackbox_text::printf::fill(&text, &[bin.to_string().as_str()]))
}

/// A text of the game's table, empty when it is missing.
pub(super) fn game_text(key: &str) -> String {
    Text::Game(label_hash(key)).resolve().unwrap_or_default()
}

/// Where the player stands with the rival of `row` while `current` is the career's bin: a rival beaten is complete, the one
/// the career is at (or one with its gate open) is in progress, and the ones further down the list are locked.
pub fn status_of(row: &RivalRow, current: u8) -> RivalStatus {
    if row.state == RivalState::Beaten {
        return RivalStatus::Complete;
    }
    if row.state == RivalState::Unlocked || row.bin == current {
        return RivalStatus::InProgress;
    }
    RivalStatus::Locked
}

/// What a list look shows of one rival besides the name.
pub(super) fn rival_info(bin: u8, status: RivalStatus, bounty: u32) -> RivalInfo {
    RivalInfo {
        rank: bin,
        portrait: fe_hash_upper(&format!("RIVAL_{bin:02}")),
        alias: game_text(&rival_key(bin, "AKA")),
        car: game_text(&rival_key(bin, "CAR")),
        strength: game_text(&rival_key(bin, "STRENGTH")),
        bounty: grouped(i64::from(bounty)),
        status,
    }
}

/// A rival as an entry of the Blacklist: the name is its label.
fn rival_entry(bin: u8, status: RivalStatus, bounty: u32) -> MenuEntry {
    MenuEntry {
        label: game_text(&rival_key(bin, "NAME")),
        enabled: true,
        value: MenuValue::Rival(rival_info(bin, status, bounty)),
        icon: None,
        flags: crate::ui::theme::EntryFlags::ROW,
    }
}

/// Whether the holder with this GUID has the focus.
fn is_focused(cx: &Cx, guid: u32) -> bool {
    let Some(focus) = cx.rt.current_button(cx.package) else { return false };
    let Some(def) = cx.rt.package(cx.package) else { return false };
    def.objects.get(focus.index).is_some_and(|o| o.guid == guid)
}

/// What a screen opened from the Blacklist pages passes on: the safe house flag, the pause menu it came from (if any)
/// and its context, and the rival the page shows. The pages open from the pause menu in the career too.
pub(super) fn carry(from: Args, rival: u8, overview: bool) -> Args {
    Args {
        safehouse: true,
        rival,
        overview,
        pause: from.pause,
        pause_ctx: from.pause_ctx,
        from_world: from.from_world,
        ..Args::default()
    }
}

/// Where the Blacklist pages go back to: the game when its key opened them (`flow_blacklist.rs`), the pause menu when
/// they were opened from it, otherwise the safe house menu.
pub(super) fn home(from: Args) -> Command {
    if from.from_world {
        return Command::Resume;
    }
    let (next, args) = match from.pause {
        true => (screen::PAUSE_MENU, Args { pause: true, pause_ctx: from.pause_ctx, ..Args::default() }),
        false => {
            (leave_screen(current_bin().unwrap_or(FIRST_RIVAL_STAGE)), Args { safehouse: true, ..Args::default() })
        }
    };
    Command::Switch(next.to_string(), args)
}

/// Leaves for [`home`].
fn go_home(cx: &mut Cx, from: Args) {
    cx.send(home(from));
}

/// The command an accepted challenge button sends: the rival's boss race starts, when the button is on.
fn challenge_command(row: RivalRow) -> Option<Command> {
    row.button_active.then_some(Command::ChallengeRival { bin: row.bin })
}

/// The rival challenge stepper (`SafeHouseRivalChallenge.fng`).
struct ChallengeLogic {
    selected: u8,
    /// The rival the screen was opened for, or 0 for the career's current one (`Args::rival`).
    asked: u8,
    /// Opened from the reputation overview (`Args::overview`): leaving goes back to it.
    overview: bool,
    /// Whether a list look draws the list of rivals (`Cx::screen_list_look`, `ListScreen::Blacklist`).
    vertical: bool,
    /// Whether the look in use draws the page of one rival's races (`ListScreen::RivalRaces`).
    races: bool,
    /// What the screen was opened with, for the menu it goes back to.
    args: Args,
}

impl ChallengeLogic {
    fn new(args: Args) -> Self {
        let (asked, overview) = (args.rival, args.overview);
        Self { selected: FIRST_RIVAL_STAGE, asked, overview, vertical: false, races: false, args }
    }

    /// Asks the look in use what it draws: the list of rivals, or the races of the one the page was opened for.
    fn ask_look(&mut self, cx: &mut Cx) {
        let one = self.args.sequence || self.overview;
        self.vertical = !one && cx.screen_list_look(ListScreen::Blacklist);
        self.races = one && cx.screen_list_look(ListScreen::RivalRaces);
        // The package answers no direction, so without this none would reach the list.
        cx.rt.set_host_directions(cx.package, self.vertical);
    }

    /// Whether the races of `row` can be run again: a beaten rival's, with the mods that allow it.
    fn replays(&self, row: &RivalRow) -> bool {
        self.overview
            && !self.args.sequence
            && crate::modding::content::career_mods::active().rematches
            && CareerHandle::shared()
                .with(|c| row.bin > c.blacklist.current_bin() || c.settings.flags.contains(Flags::CAREER_COMPLETE))
                .unwrap_or(false)
    }

    /// Leaves for the screen the player came from: the reputation overview at this rival, or the safe house menu.
    fn back(&self, cx: &mut Cx) {
        if self.overview {
            return super::reputation_overview::open(cx, self.selected, self.args);
        }
        go_home(cx, self.args);
    }

    /// Opens the selected rival's page: the list of its sheets and the challenge, which also leads to the bio.
    fn view_rival(&self, cx: &mut Cx) {
        let args = carry(self.args, self.selected, false);
        cx.send(Command::Switch(super::reputation_overview::package(args.pause).to_string(), args));
    }

    /// The row of the selected rival, when there is a career.
    fn selected_row(&self) -> Option<RivalRow> {
        career_rows().into_iter().find(|row| row.bin == self.selected)
    }

    fn fill(&self, cx: &mut Cx) {
        let Some(row) = self.selected_row() else { return };
        media::bind(cx, row.bin);
        let replay = self.replays(&row);
        legs::bind(cx, row.bin, replay);
        if let Some(title) = rank_title(row.bin) {
            cx.text_group(CHALLENGE_TITLE, &title);
        }
        cx.label_group(CHALLENGE_NAME, label_hash(&rival_key(row.bin, "NAME")));
        cx.text_group(CHALLENGE_BOUNTY, &grouped(i64::from(row.bounty_needed)));
        cx.hide(CHALLENGE_DEFEATED, row.state != RivalState::Beaten || replay);
        if let Some(text) = cx.guid(CHALLENGE_TEXT) {
            let alpha = if row.button_active && !self.args.sequence { 255 } else { disabled::TEXT_ALPHA };
            cx.rt.set_alpha(text, alpha);
        }
    }

    fn step(&mut self, cx: &mut Cx, right: bool) {
        if self.overview {
            return;
        }
        let next = step_bin(self.selected, right);
        if next == self.selected {
            return;
        }
        self.select(cx, next);
        if self.vertical {
            crate::audio::menu::request(if right { PAD_RIGHT } else { PAD_LEFT });
        }
    }

    /// Goes to a rival. A look that draws the list needs nothing from the package, whose own page would play its opening
    /// again, with its sounds, for every rival.
    fn select(&mut self, cx: &mut Cx, bin: u8) {
        self.selected = bin;
        if !self.vertical {
            self.fill(cx);
        }
    }

    /// Accept on the challenge button starts the rival's boss race, when the button is on. Accept anywhere else is
    /// Continue, which leaves like Back.
    fn accept(&self, cx: &mut Cx) {
        if self.args.sequence {
            return self.back(cx);
        }
        if self.vertical && !self.overview {
            return self.view_rival(cx);
        }
        if !self.overview && !is_focused(cx, CHALLENGE_HOLDER) {
            return self.back(cx);
        }
        let Some(command) = self.selected_row().and_then(challenge_command) else { return };
        cx.send(command);
    }
}

impl ScreenLogic for ChallengeLogic {
    fn faces_board(&self) -> bool {
        self.args.safehouse && self.vertical
    }

    fn footer(&self) -> Footer {
        match (self.args.sequence, self.overview) {
            (true, _) => Footer::RivalResult,
            (false, true) => Footer::BackAccept,
            _ => Footer::Standard,
        }
    }

    fn start(&mut self, cx: &mut Cx) {
        self.ask_look(cx);
        post_opening(cx, &[RIVAL_OPENED_CAREER, RIVAL_LIST_READY, RIVAL_CONTENT_START]);
        if let Some(bin) = current_bin() {
            self.selected = start_bin(bin);
        }
        if self.asked != 0 {
            self.selected = start_bin(self.asked);
        }
        self.fill(cx);
    }

    fn tick(&mut self, cx: &mut Cx, _dt: f32) {
        let listed = self.vertical;
        self.ask_look(cx);
        // The package's page is on screen from now: it shows the rival the list was on.
        if listed && !self.vertical {
            self.fill(cx);
        }
    }

    fn vertical(&self) -> bool {
        self.vertical || self.races
    }

    /// Up and Down step the list as Left and Right step the package's stepper.
    fn rotate_pad(&self) -> bool {
        self.vertical
    }

    fn list(&self, assets: &UiAssets) -> Option<MenuList> {
        if self.races {
            let row = self.selected_row()?;
            let beaten = row.state == RivalState::Beaten;
            return Some(super::rival_card::races_page(assets, row.bin, self.replays(&row), beaten));
        }
        if !self.vertical {
            return None;
        }
        let current = start_bin(current_bin().unwrap_or(FIRST_RIVAL_STAGE));
        let rows = career_rows();
        let entries = rows.iter().map(|row| rival_entry(row.bin, status_of(row, current), row.bounty_needed)).collect();
        let beaten = rows.iter().filter(|row| row.state == RivalState::Beaten).count();
        Some(MenuList {
            title: game_text("TITLE_BLACKLIST_INGAME"),
            message: format!("{beaten}/{}", rows.len()),
            entries,
            selected: rows.iter().position(|row| row.bin == self.selected).unwrap_or(0),
            first: 0,
            hints: Vec::new(),
            style: MenuStyle::Blacklist,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        })
    }

    fn pick_row(&mut self, cx: &mut Cx, row: usize, pick: Pick) {
        // The races of one rival are not a choice: a press is the button's.
        if self.args.sequence || self.overview {
            if matches!(pick, Pick::Press(..)) {
                cx.press_sound(|cx| self.accept(cx));
            }
            return;
        }
        let Some(picked) = career_rows().get(row).map(|row| row.bin) else { return };
        if self.selected != picked {
            self.select(cx, picked);
        }
        if matches!(pick, Pick::Press(..)) {
            self.view_rival(cx);
            crate::audio::menu::request(blackbox_feng::ids::BUTTON_PRESSED);
        }
    }

    // The installed Continue holder can consume Accept without sending a PAD_ACCEPT message.
    fn pad_pressed(&mut self, cx: &mut Cx, bits: u32) {
        if bits & pad::ACCEPT != 0 {
            cx.press_sound(|cx| self.accept(cx));
        }
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        match message {
            PAD_LEFT | PAD_RIGHT if self.args.sequence => {}
            PAD_LEFT => self.step(cx, false),
            PAD_RIGHT => self.step(cx, true),
            PAD_BACK => self.back(cx),
            _ => {}
        }
    }
}

/// The logic for `name` (lower case) when it is one of this module's screens.
pub fn make(name: &str, args: Args) -> Option<Box<dyn ScreenLogic>> {
    if name == screen::SAFE_HOUSE_RIVAL_CHALLENGE.to_ascii_lowercase() {
        return Some(Box::new(ChallengeLogic::new(args)));
    }
    if name == screen::SAFE_HOUSE_RIVAL_BIO.to_ascii_lowercase() {
        return Some(Box::new(BioLogic::new(args)));
    }
    None
}

#[cfg(test)]
#[path = "blacklist_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "blacklist_playtest.rs"]
mod playtest;

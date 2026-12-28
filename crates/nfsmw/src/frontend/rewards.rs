//! The milestone rewards screen (`PostRace_MilestoneRewards.fng`): what a chase banked, one row at a time, and the total
//! of the rows shown so far. The flow opens it with the chase's [`RewardsReport`] (`post_race.rs`,
//! `Frontend::poll_race`): after every escape in free roam, and after a race's chase that banked milestones. The package
//! has one text line for the row and one for its bounty, so each row takes its turn once the package's entrance has
//! finished: the row's icon plays its reveal, then moves to its slot in the row of small icons, and the package's message
//! at the end of that brings the next row. When the rows run out the icon goes, the lines leave and both panels slide,
//! which plays the total's flourish. The sounds are the package's own events (`audio/menu.rs`). Continue leaves through
//! the package's own script; its end opens the chase's statistics page when the report has one, else goes back to the
//! game (`docs/specs/pursuit-escape-results.md` section 2).
//!
//! A look that draws the results itself (`Cx::screen_list_look`) counts the page out in about two seconds instead **[ours]**:
//! the package plays nothing of its rows, so the logic asks for the original's sounds as each row lands and as the total is
//! hit ([`Tally`]). A press ends the count, and the next one is the package's Continue.

use blackbox_feng::fe_hash_upper;

use super::ids;
use super::logic::{Command, Cx, Footer, ListScreen, ScreenLogic};
use super::post_race::lap_time;
use super::pursuit_pages::{self, Line, Mark};
use crate::i18n::{self, fmt::grouped, t};
use crate::ui::UiAssets;
use crate::ui::theme::{Beat, Count, Headline, MenuEntry, MenuIcon, MenuList, Tally};
use crate::viewer::{RewardLine, RewardsReport};

/// The milestone's line and its bounty line, and the total at the foot, by name hash.
const MILESTONE_LINE: u32 = 0xE526_D0D2;
const BOUNTY_LINE: u32 = 0xE104_5A4F;
const TOTAL_LINE: u32 = 0x324F_7792;

/// The language labels of the two bounty lines' words, `Bounty` and `Total Bounty` **[exe]**.
const BOUNTY_WORD: u32 = 0x29B1_B96A;
const TOTAL_WORD: u32 = 0x5CCF_949A;

/// The big icon of the row, and its reveal script.
const ICON: u32 = 0xFCC8A;
const REVEAL: u32 = 0x5079_C8F8;
/// The package's message when a row's icon has moved to its slot: the next row comes **[exe]** **[install]**.
const ROW_DONE: u32 = 0x0D3C_3DE7;
/// Seconds of the icon's reveal (3000 FEng ticks at 1200 a second): when it has played, the icon moves to its slot in the
/// row of small icons **[exe]**.
const REVEAL_SECS: f32 = 2.5;
/// Seconds of the slot script, at whose end the package posts [`ROW_DONE`] **[install]**: the wait for a row whose icon
/// has no slot.
const SLOT_SECS: f32 = 0.36;
/// The slot script of each row icon (`POS0` to `POS8`, `POS00`), by the icon's texture **[install]**: the script moves the
/// big icon onto its small icon, lights that one and posts [`ROW_DONE`].
const SLOTS: [(&str, &str); 10] = [
    ("Milestone_Pursuit_Duration", "POS0"),
    ("Cops_TakenOut_Icon", "POS00"),
    ("Milestone_PursuitBounty", "POS1"),
    ("Milestone_Infractions", "POS2"),
    ("Milestone_Cost_To_State", "POS3"),
    ("Milestone_Roadblocks", "POS4"),
    ("Milestone_SpikeStrips", "POS5"),
    ("Cops_Damaged_Icon", "POS6"),
    ("Milestone_Pursuit_MinTime", "POS7"),
    ("Milestone_Pursuit_MaxTime", "POS8"),
];

/// The slot script of a row's icon; `None` for an icon with no slot.
fn slot_of(icon: &str) -> Option<u32> {
    SLOTS.iter().find(|(texture, _)| texture.eq_ignore_ascii_case(icon)).map(|(_, script)| fe_hash_upper(script))
}
/// The script that takes the row's two lines away once the rows have run out **[exe]**.
const LINES_OUT: u32 = 0x0331_13AC;
/// The big icon's hide script, and the two panels with the slide they play once the rows have run out **[exe]**; the
/// upper panel's slide plays the dialog-out sound and dims the Milestones tab.
const HIDE: u32 = 0x0016_A259;
const PANELS: [u32; 2] = [0x962B_9C62, 0xEC85_C7E4];
/// `POS2`, the panels' slide.
const PANEL_SLIDE: u32 = 0x001B_20C3;

/// The original's sounds of a milestone's symbol, by trigger: it appears, and it goes to its slot.
const SYMBOL_ON: i32 = 17;
const SYMBOL_MOVE: i32 = 18;

/// The sounds of a beat of the count. The total's flourish has the symbol's sound in the original too; a row's amount goes into
/// the total as its symbol goes to its slot there.
fn play(beat: Beat, milestone: bool) {
    crate::audio::menu::request_trigger(SYMBOL_ON);
    if beat == Beat::Total || milestone {
        crate::audio::menu::request_trigger(SYMBOL_MOVE);
    }
}

/// Shows a [`RewardsReport`].
pub struct RewardsLogic {
    report: RewardsReport,
    shown: usize,
    /// The bounty of the rows shown so far: the total line.
    total: u32,
    /// Seconds since the row came up; `None` once its icon has gone to its slot (or the rows have run out).
    row_age: Option<f32>,
    /// Whether the package's entrance is over, and whether the look in use draws the rows itself.
    entered: bool,
    listed: bool,
    /// The count of a look that draws the rows itself.
    tally: Tally,
}

impl RewardsLogic {
    pub fn new(report: RewardsReport) -> Self {
        let tally = Tally::new(report.lines.iter().map(|line| line.milestone));
        Self { report, shown: 0, total: 0, row_age: None, entered: false, listed: false, tally }
    }

    /// The first row, once the entrance is over and unless the look draws the rows itself.
    fn begin(&mut self, cx: &mut Cx) {
        let untouched = self.row_age.is_none() && self.shown == 0 && self.total == 0;
        if self.entered && !self.listed && untouched {
            self.fill(cx);
        }
    }

    /// The total of the rows, how long the chase took and what it cost.
    fn headline(&self) -> Headline {
        let total = self.report.lines.iter().fold(0u32, |sum, line| sum.saturating_add(line.bounty));
        let chase = self.report.pursuit.as_ref();
        let facts = chase.map(|chase| {
            let cost = grouped(i64::from(chase.cost_to_state));
            vec![(t!("results-chase-time"), lap_time(chase.secs)), (t!("results-chase-cost"), cost)]
        });
        let counted = self.tally.counted(self.report.lines.iter().map(|line| line.bounty));
        Headline {
            figure: grouped(i64::from(total)),
            won: true,
            facts: facts.unwrap_or_default(),
            count: Some(Count { figure: grouped(i64::from(counted)), tally: self.tally.clone() }),
            ..Headline::default()
        }
    }

    /// The count goes on by `dt` seconds. It is not counted out with motion reduced.
    fn count(&mut self, cx: &Cx, dt: f32) {
        if !self.entered {
            return;
        }
        if cx.settings.hud_options.motion_reduction && !self.tally.done() {
            self.tally.settle();
            play(Beat::Total, false);
        }
        for beat in self.tally.advance(dt) {
            let milestone = matches!(beat, Beat::Row(i) if self.report.lines.get(i).is_some_and(|line| line.milestone));
            play(beat, milestone);
        }
    }

    /// A row as a line of the page: its picture, what it is and what it paid. A milestone stands out.
    fn entry(line: &RewardLine) -> MenuEntry {
        let value = (line.bounty > 0).then(|| grouped(i64::from(line.bounty)));
        let icon = MenuIcon { texture: fe_hash_upper(line.icon), uv: [0.0, 0.0, 1.0, 1.0] };
        let text = Line { label: line.text.clone(), value, mark: Mark::None };
        MenuEntry { icon: Some(icon), ..text.entry(line.milestone) }
    }

    fn fill(&mut self, cx: &mut Cx) {
        let Some(line) = self.report.lines.get(self.shown) else { return };
        // The row's icon takes its texture and plays its reveal: the icon's script posts the messages that bring the
        // row's line, the bounty line and the total in, one after the other.
        if let Some(icon) = cx.guid(ICON) {
            cx.rt.set_texture(icon, fe_hash_upper(line.icon));
            cx.rt.run_script(icon, REVEAL);
        }
        self.row_age = Some(0.0);
        self.total = self.total.saturating_add(line.bounty);
        cx.text_object(MILESTONE_LINE, &line.text);
        // A row that paid nothing has no bounty line **[exe]**.
        let bounty = match line.bounty {
            0 => String::new(),
            paid => format!("{}: {}", i18n::game_or_error(BOUNTY_WORD), grouped(i64::from(paid))),
        };
        cx.text_object(BOUNTY_LINE, &bounty);
        let total = grouped(i64::from(self.total));
        cx.text_object(TOTAL_LINE, &format!("{}: {total}", i18n::game_or_error(TOTAL_WORD)));
    }

    /// The next row, or the lines taken away when the rows have run out.
    fn next(&mut self, cx: &mut Cx) {
        if self.shown + 1 < self.report.lines.len() {
            self.shown += 1;
            self.fill(cx);
            return;
        }
        if self.shown == self.report.lines.len() {
            return;
        }
        self.shown = self.report.lines.len();
        self.row_age = None;
        if let Some(icon) = cx.guid(ICON) {
            cx.rt.run_script(icon, HIDE);
        }
        cx.script(MILESTONE_LINE, LINES_OUT);
        cx.script(BOUNTY_LINE, LINES_OUT);
        for panel in PANELS {
            cx.script(panel, PANEL_SLIDE);
        }
    }

    /// The row's icon goes to its slot once its reveal has played; a row whose icon has no slot goes on by itself.
    fn send_to_slot(&mut self, cx: &mut Cx) {
        self.row_age = None;
        let slot = self.report.lines.get(self.shown).and_then(|line| slot_of(line.icon));
        let (Some(slot), Some(icon)) = (slot, cx.guid(ICON)) else {
            self.next(cx);
            return;
        };
        cx.rt.run_script(icon, slot);
    }
}

impl ScreenLogic for RewardsLogic {
    // The first row waits for the package's entrance: `INIT_COMPLETE`, below.
    fn start(&mut self, cx: &mut Cx) {
        self.listed = cx.screen_list_look(ListScreen::Results);
    }

    fn vertical(&self) -> bool {
        self.listed
    }

    fn footer(&self) -> Footer {
        match self.listed {
            true => Footer::Continue,
            false => Footer::Standard,
        }
    }

    fn list(&self, _assets: &UiAssets) -> Option<MenuList> {
        if !self.listed {
            return None;
        }
        let entries = self.report.lines.iter().map(Self::entry);
        Some(pursuit_pages::list_of(t!("results-bounty-earned"), self.headline(), entries))
    }

    fn tick(&mut self, cx: &mut Cx, dt: f32) {
        self.listed = cx.screen_list_look(ListScreen::Results);
        self.begin(cx);
        if self.listed {
            self.count(cx, dt);
        }
        let Some(age) = self.row_age.as_mut() else { return };
        *age += dt;
        let waited = match self.report.lines.get(self.shown).and_then(|line| slot_of(line.icon)) {
            Some(_) => REVEAL_SECS,
            None => REVEAL_SECS + SLOT_SECS,
        };
        if *age >= waited {
            self.send_to_slot(cx);
        }
    }

    fn hurry(&mut self) -> bool {
        let ended = self.listed && self.entered && self.tally.finish();
        if ended {
            play(Beat::Total, false);
        }
        ended
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        match message {
            ids::INIT_COMPLETE => {
                self.entered = true;
                self.begin(cx);
            }
            ROW_DONE => self.next(cx),
            // The package's own leave animation runs on accept; its end is the way out.
            ids::EXIT_COMPLETE => match self.report.pursuit {
                Some(report) => cx.send(Command::ShowPursuitResults(report)),
                None => cx.send(Command::Resume),
            },
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_row_icon_has_its_slot_script() {
        assert_eq!(slot_of("Milestone_Pursuit_Duration"), Some(0x001B_20C1), "POS0");
        assert_eq!(slot_of("Cops_TakenOut_Icon"), Some(0x037F_3911), "POS00");
        assert_eq!(slot_of("Milestone_Pursuit_MaxTime"), Some(0x001B_20C9), "POS8");
        assert_eq!(slot_of("Milestone_Main"), None);
        assert_eq!(PANEL_SLIDE, fe_hash_upper("POS2"));
        assert_eq!(HIDE, fe_hash_upper("HIDE"));
    }

    #[test]
    fn a_look_that_draws_the_rows_itself_gets_them_all_under_their_total() {
        let mut logic = RewardsLogic::new(RewardsReport::sample());
        let headline = logic.headline();
        assert_eq!((headline.figure.as_str(), headline.facts.len()), ("9,000", 2), "with the time and the cost");
        logic.report.pursuit = None;
        assert!(logic.headline().facts.is_empty(), "a race's chase has no page of its own");
    }

    #[test]
    fn a_page_is_counted_out_once_with_the_originals_sounds_and_a_press_ends_it() {
        let sounds = crate::audio::menu::take;
        let mut logic = RewardsLogic::new(RewardsReport::sample());
        (logic.listed, logic.entered) = (true, true);
        sounds();
        let beats = logic.tally.advance(0.3);
        assert_eq!(beats, [Beat::Row(0)]);
        play(beats[0], false);
        assert_eq!(sounds(), [SYMBOL_ON]);
        assert_ne!(logic.headline().count.unwrap().figure, "9,000", "still counting");
        assert!(logic.hurry());
        assert_eq!(sounds(), [SYMBOL_ON, SYMBOL_MOVE]);
        assert_eq!(logic.headline().count.unwrap().figure, "9,000");
        assert!(!logic.hurry(), "the second press is Continue's");
        assert!(sounds().is_empty(), "and nothing is played again");
        let mut packaged = RewardsLogic::new(RewardsReport::sample());
        packaged.entered = true;
        assert!(!packaged.hurry(), "the package's own rows are left alone");
    }

    #[test]
    fn every_row_has_its_picture_and_a_milestone_stands_out() {
        let entries: Vec<MenuEntry> = RewardsReport::sample().lines.iter().map(RewardsLogic::entry).collect();
        assert!(entries.iter().all(|entry| entry.icon.is_some_and(|icon| icon.texture != 0)));
        let mine = |entry: &MenuEntry| matches!(&entry.value, crate::ui::theme::MenuValue::Result(line) if line.mine);
        assert_eq!(entries.iter().map(mine).collect::<Vec<_>>(), [false, false, true]);
    }

    #[test]
    fn the_sample_report_is_an_escape_with_its_statistics_page() {
        let report = RewardsReport::sample();
        assert_eq!(report.lines.len(), 3);
        assert_eq!(report.lines.iter().map(|l| l.bounty).sum::<u32>(), 9_000);
        assert!(report.pursuit.is_some_and(|page| page.page == crate::viewer::PursuitPage::Chase));
    }
}

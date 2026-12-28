//! The end-game pages (`docs/specs/career-rapsheet-2.md` section 3): `GameWon.fng` and the three `_ENDGAME` rap sheet pages.
//! Their classes are one tiny logic whose only job is to run the end-game step when the page is done, and the step is the
//! chain of `flow_endgame.rs`. Here a page is done when Accept or Back closes it, which takes the chain to the next page.
//! The package's own scripts still run, so the page draws as the original's does.
//!
//! `GameWon.fng` tells its story in four texts that follow each other, and ends on the game's logo. A look with a page of its
//! own (`MenuStyle::Story`) gets the text of the moment, at the times the package's scripts change it. A look with its own
//! rap sheet gets the last page as a list that tells itself (`rap_sheet/desk/warrant.rs`); as in its normal rap sheet the
//! two login pages have nothing to ask and go straight on.

use blackbox_feng::ids::{PAD_ACCEPT, PAD_BACK};

use crate::career::CareerHandle;
use crate::frontend::career_screens::rap_sheet::desk::{Desk, warrant};
use crate::frontend::ids::screen;
use crate::frontend::logic::{Command, Cx, Footer, ListScreen, ScreenLogic};
use crate::ui::theme::{DEFAULT_ASPECT, MenuEntry, MenuIcon, MenuList, MenuStyle};
use crate::ui::{Text, UiAssets};

/// The end-game pages of the port, in lower case: `GameWon.fng` and the rap sheet pages the counter pushes.
const END_GAME_PAGES: [&str; 4] = [
    screen::GAME_WON,
    screen::RAP_SHEET_LOGIN_ENDGAME,
    screen::RAP_SHEET_LOGIN2_ENDGAME,
    screen::RAP_SHEET_MAIN_ENDGAME,
];

/// Those of them that belong to the rap sheet.
const RAP_SHEET_PAGES: [&str; 3] =
    [screen::RAP_SHEET_LOGIN_ENDGAME, screen::RAP_SHEET_LOGIN2_ENDGAME, screen::RAP_SHEET_MAIN_ENDGAME];

/// The title of the win screen ("Congratulations!"), its picture (`ENDGAME`) and the game's logo.
const TITLE: u32 = 0x6BBE_66AB;
const PICTURE: u32 = 0x8E19_7C10;
const LOGO: u32 = 0x0CD5_5E13;
/// The texts of the win screen, and the second each gives way to the next, from the package's scripts.
const TEXTS: [(u32, f32); 4] = [(0x0F01_3530, 5.0), (0x5665_68FF, 12.75), (0x5665_6900, 20.5), (0x5665_6901, 28.333)];

/// Who draws an end-game page, and what it is when that is the look in use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    Package,
    /// The win screen (`ListScreen::Story`).
    Story,
    /// A login page of the rap sheet (`ListScreen::RapSheet`).
    Login,
    /// The last page of the rap sheet, with the warrant.
    Warrant,
}

/// The logic of an end-game page: Accept or Back closes it, and the end-game chain opens the next page.
#[derive(Default)]
pub struct EndGamePage {
    kind: Kind,
    /// Seconds since the page opened.
    age: f32,
    /// The rap sheet's list, and the step of the warrant it was made for.
    sheet: Option<MenuList>,
    step: Option<warrant::Step>,
    /// The page is done.
    closed: bool,
}

/// Which text of the win screen shows `age` seconds after it opened; the number of texts for the logo after them.
fn text_at(age: f32) -> usize {
    TEXTS.iter().position(|(_, end)| age < *end).unwrap_or(TEXTS.len())
}

impl Kind {
    /// The kind of the page `name` in a look that draws the win screen itself (`story`) and the rap sheet (`rap_sheet`).
    fn of(name: &str, story: bool, rap_sheet: bool) -> Kind {
        let is = |page: &str| name.eq_ignore_ascii_case(page);
        match rap_sheet && is_rap_sheet_page(name) {
            true if is(screen::RAP_SHEET_MAIN_ENDGAME) => Kind::Warrant,
            true => Kind::Login,
            false if story && is(screen::GAME_WON) => Kind::Story,
            false => Kind::Package,
        }
    }
}

impl EndGamePage {
    fn close(&mut self, cx: &mut Cx) {
        if !self.closed {
            self.closed = true;
            cx.send(Command::Pop);
        }
    }

    /// Makes the warrant's list again when its next step has come.
    fn tell(&mut self) {
        let step = warrant::step_at(self.age);
        if self.step == Some(step) {
            return;
        }
        self.step = Some(step);
        self.sheet = CareerHandle::shared().with(|career| warrant::page(career, step)).or_else(|| Some(Desk::blank()));
    }

    /// The win screen as the look in use draws it.
    fn story(&self) -> MenuList {
        let picture = |texture| MenuEntry {
            icon: Some(MenuIcon { texture, uv: [0.0, 0.0, 1.0, 1.0] }),
            ..MenuEntry::plain("", true)
        };
        let at = text_at(self.age);
        MenuList {
            title: Text::Game(TITLE).show(),
            message: TEXTS.get(at).map(|(label, _)| Text::Game(*label).show()).unwrap_or_default(),
            entries: vec![picture(PICTURE), picture(LOGO)],
            selected: at,
            first: 0,
            hints: Vec::new(),
            style: MenuStyle::Story,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        }
    }
}

impl ScreenLogic for EndGamePage {
    fn start(&mut self, cx: &mut Cx) {
        let [story, rap_sheet] = [ListScreen::Story, ListScreen::RapSheet].map(|list| cx.screen_list_look(list));
        self.kind = Kind::of(cx.name, story, rap_sheet);
        match self.kind {
            Kind::Warrant => self.tell(),
            Kind::Login => self.sheet = Some(Desk::blank()),
            Kind::Package | Kind::Story => {}
        }
    }

    fn tick(&mut self, cx: &mut Cx, dt: f32) {
        self.age += dt.max(0.0);
        match self.kind {
            Kind::Login => self.close(cx),
            Kind::Warrant if self.age >= warrant::END => self.close(cx),
            Kind::Warrant => self.tell(),
            Kind::Package | Kind::Story => {}
        }
    }

    fn vertical(&self) -> bool {
        self.kind != Kind::Package
    }

    fn footer(&self) -> Footer {
        match self.kind {
            Kind::Package => Footer::default(),
            Kind::Login => Footer::Loading { waits: false },
            Kind::Story | Kind::Warrant => Footer::Continue,
        }
    }

    fn list(&self, _: &UiAssets) -> Option<MenuList> {
        match self.kind {
            Kind::Package => None,
            Kind::Story => Some(self.story()),
            Kind::Login | Kind::Warrant => self.sheet.clone(),
        }
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        match message {
            PAD_ACCEPT | PAD_BACK => self.close(cx),
            _ => {}
        }
    }
}

/// Whether `name` (any case) is an end-game page.
pub fn is_end_game_page(name: &str) -> bool {
    END_GAME_PAGES.iter().any(|page| name.eq_ignore_ascii_case(page))
}

/// Whether `name` (any case) is an end-game page of the rap sheet.
pub fn is_rap_sheet_page(name: &str) -> bool {
    RAP_SHEET_PAGES.iter().any(|page| name.eq_ignore_ascii_case(page))
}

/// The logic for `name` when it is an end-game page.
pub fn make(name: &str) -> Option<Box<dyn ScreenLogic>> {
    match is_end_game_page(name) {
        true => Some(Box::new(EndGamePage::default())),
        false => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_win_screen_and_the_three_rap_sheet_pages_are_end_game_pages() {
        assert!(is_end_game_page("GameWon.fng"));
        assert!(is_end_game_page("rapsheetlogin_endgame.fng"));
        assert!(is_end_game_page("RapSheetLogin2_ENDGAME.fng"));
        assert!(is_end_game_page("RapSheetMain_ENDGAME.fng"));
    }

    #[test]
    fn the_win_screen_tells_its_texts_in_turn_and_ends_on_the_logo() {
        let page = |age| {
            EndGamePage { kind: Kind::Story, age, ..EndGamePage::default() }.list(&UiAssets::empty()).expect("a page")
        };
        assert_eq!([0.0, 6.0, 13.0, 21.0, 40.0].map(|age| page(age).selected), [0, 1, 2, 3, 4]);
        assert!(page(40.0).message.is_empty(), "the logo alone");
        assert_eq!(page(0.0).title, page(40.0).title, "one page to the look's clock");
        assert!(EndGamePage::default().list(&UiAssets::empty()).is_none(), "the package draws it otherwise");
    }

    #[test]
    fn a_look_draws_the_pages_it_has_a_list_for() {
        let of = |name| Kind::of(name, true, true);
        assert_eq!(of("GameWon.fng"), Kind::Story);
        assert_eq!(of("RapSheetLogin_ENDGAME.fng"), Kind::Login);
        assert_eq!(of("rapsheetlogin2_endgame.fng"), Kind::Login);
        assert_eq!(of("RapSheetMain_ENDGAME.fng"), Kind::Warrant);
        for name in END_GAME_PAGES {
            assert_eq!(Kind::of(name, false, false), Kind::Package, "{name}");
        }
    }

    #[test]
    fn the_warrant_can_be_left_and_a_login_page_offers_nothing() {
        let footer = |kind| EndGamePage { kind, ..EndGamePage::default() }.footer();
        assert_eq!(footer(Kind::Warrant), Footer::Continue);
        assert_eq!(footer(Kind::Login), Footer::Loading { waits: false });
        assert_eq!(footer(Kind::Package), Footer::default());
    }

    #[test]
    fn the_normal_rap_sheet_and_other_screens_are_not() {
        assert!(!is_end_game_page("RapSheetLogin.fng"));
        assert!(!is_end_game_page("RapSheetMain.fng"));
        assert!(!is_end_game_page("Credits.fng"));
        assert!(make("MainMenu_Sub.fng").is_none());
        assert!(make("GameWon.fng").is_some());
    }
}

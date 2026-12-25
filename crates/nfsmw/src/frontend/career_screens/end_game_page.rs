//! The end-game pages (`docs/specs/career-rapsheet-2.md` section 3): `GameWon.fng` and the three `_ENDGAME` rap sheet pages.
//! Their classes are one tiny logic whose only job is to run the end-game step when the page is done, and the step is the
//! chain of `flow_endgame.rs`. Here a page is done when Accept or Back closes it, which takes the chain to the next page.
//! The package's own scripts still run, so the page draws as the original's does.
//!
//! `GameWon.fng` tells its story in four texts that follow each other, and ends on the game's logo. A look with a page of its
//! own (`MenuStyle::Story`) gets the text of the moment, at the times the package's scripts change it.

use blackbox_feng::ids::{PAD_ACCEPT, PAD_BACK};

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

/// The title of the win screen ("Congratulations!"), its picture (`ENDGAME`) and the game's logo.
const TITLE: u32 = 0x6BBE_66AB;
const PICTURE: u32 = 0x8E19_7C10;
const LOGO: u32 = 0x0CD5_5E13;
/// The texts of the win screen, and the second each gives way to the next, from the package's scripts.
const TEXTS: [(u32, f32); 4] = [(0x0F01_3530, 5.0), (0x5665_68FF, 12.75), (0x5665_6900, 20.5), (0x5665_6901, 28.333)];

/// The logic of an end-game page: Accept or Back closes it, and the end-game chain opens the next page.
#[derive(Default)]
pub struct EndGamePage {
    /// The page is the win screen, and the look in use draws it from its list (`ListScreen::Story`).
    listed: bool,
    /// Seconds since the page opened.
    age: f32,
}

/// Which text of the win screen shows `age` seconds after it opened; the number of texts for the logo after them.
fn text_at(age: f32) -> usize {
    TEXTS.iter().position(|(_, end)| age < *end).unwrap_or(TEXTS.len())
}

impl ScreenLogic for EndGamePage {
    fn start(&mut self, cx: &mut Cx) {
        self.listed = cx.name.eq_ignore_ascii_case(screen::GAME_WON) && cx.screen_list_look(ListScreen::Story);
    }

    fn tick(&mut self, _: &mut Cx, dt: f32) {
        self.age += dt.max(0.0);
    }

    fn vertical(&self) -> bool {
        self.listed
    }

    fn footer(&self) -> Footer {
        match self.listed {
            true => Footer::Continue,
            false => Footer::default(),
        }
    }

    fn list(&self, _: &UiAssets) -> Option<MenuList> {
        let picture = |texture| MenuEntry {
            icon: Some(MenuIcon { texture, uv: [0.0, 0.0, 1.0, 1.0] }),
            ..MenuEntry::plain("", true)
        };
        let at = text_at(self.age);
        self.listed.then(|| MenuList {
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
        })
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        match message {
            PAD_ACCEPT | PAD_BACK => cx.send(Command::Pop),
            _ => {}
        }
    }
}

/// Whether `name` (any case) is an end-game page.
pub fn is_end_game_page(name: &str) -> bool {
    END_GAME_PAGES.iter().any(|page| name.eq_ignore_ascii_case(page))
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
        let page = |age| EndGamePage { listed: true, age }.list(&UiAssets::empty()).expect("a page");
        assert_eq!([0.0, 6.0, 13.0, 21.0, 40.0].map(|age| page(age).selected), [0, 1, 2, 3, 4]);
        assert!(page(40.0).message.is_empty(), "the logo alone");
        assert_eq!(page(0.0).title, page(40.0).title, "one page to the look's clock");
        assert!(EndGamePage::default().list(&UiAssets::empty()).is_none(), "the package draws it otherwise");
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

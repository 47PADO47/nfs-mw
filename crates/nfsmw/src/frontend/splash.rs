//! The title screen (docs/specs/frontend-menus.md, section 4): the package fades its text in and tells the game
//! (`INIT_COMPLETE`) after about five seconds; from then on accept or start goes on to the main menu. A look with a page of its
//! own (`MenuStyle::Splash`) gets the same picture, logo, notice and prompt as a list.

use blackbox_feng::ids::{PAD_ACCEPT, PAD_START};

use super::ids;
use super::logic::{Command, Cx, Footer, ListScreen, ScreenLogic};
use crate::ui::theme::{DEFAULT_ASPECT, MenuEntry, MenuIcon, MenuList, MenuStyle};
use crate::ui::{Text, UiAssets};

/// Objects the original hides or relabels at start-up.
const HD_GROUP: u32 = 0x534C_C377;
const START_CLICK: u32 = 0x13CF_446D;
const MOUSE_CLICK: u32 = 0x8C0B_D743;
/// A console licence line (`Licensed by ...`) that has no meaning on the PC.
const LICENCE_LINE: u32 = 0x4B98_C4B9;
const ESRB_ICON: u32 = 0x43D4_1F73;
/// The group that shows the prompt, and its label: `Press START`.
const PROMPT: u32 = 0xC4DF_3FF2;
const PRESS_START: u32 = 0x9B58_0A55;
/// `CURRENT_GEN_WIDESCREEN`: the game sends it to the widescreen package, which shows its wide art on it.
const WIDESCREEN: u32 = 0xCB83_5EE3;
/// The wide picture (`WS_MwSplashBack`), the game's logo and the copyright notice.
const PICTURE: u32 = 0x531A_68C8;
const LOGO: u32 = 0x0CD5_5E13;
const NOTICE: u32 = 0xA7EB_C389;

#[derive(Default)]
pub struct Splash {
    allow_continue: bool,
    /// The look in use draws the page from its list (`ListScreen::Title`).
    listed: bool,
}

impl ScreenLogic for Splash {
    fn sound_trigger(
        &mut self,
        _: &blackbox_feng::Runtime,
        _: blackbox_feng::PackageId,
        _: u32,
        cue: Option<i32>,
    ) -> Option<i32> {
        cue.filter(|_| self.allow_continue)
    }

    fn vertical(&self) -> bool {
        self.listed
    }

    fn footer(&self) -> Footer {
        match self.listed {
            // The prompt is the page's own, large: no hint repeats it.
            true => Footer::Loading { waits: false },
            false => Footer::default(),
        }
    }

    fn list(&self, _: &UiAssets) -> Option<MenuList> {
        let picture = |texture| MenuEntry {
            icon: Some(MenuIcon { texture, uv: [0.0, 0.0, 1.0, 1.0] }),
            ..MenuEntry::plain("", true)
        };
        let mut entries = vec![picture(PICTURE), picture(LOGO)];
        if self.allow_continue {
            entries.push(MenuEntry::plain(Text::Game(PRESS_START).show(), true));
        }
        self.listed.then(|| MenuList {
            title: String::new(),
            message: Text::Game(NOTICE).show(),
            selected: entries.len() - 1,
            entries,
            first: 0,
            hints: Vec::new(),
            style: MenuStyle::Splash,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        })
    }

    fn start(&mut self, cx: &mut Cx) {
        self.listed = cx.screen_list_look(ListScreen::Title);
        crate::audio::menu::request_trigger(127);
        for hidden in [HD_GROUP, START_CLICK, MOUSE_CLICK, LICENCE_LINE, ESRB_ICON] {
            cx.hide(hidden, true);
        }
        cx.label_group(PROMPT, PRESS_START);
        if cx.name.to_ascii_lowercase().starts_with("ws_") {
            cx.rt.post_to_package(cx.package, WIDESCREEN);
        }
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        match message {
            ids::INIT_COMPLETE => self.allow_continue = true,
            PAD_ACCEPT | PAD_START if self.allow_continue => cx.send(Command::NextBootStep),
            _ => {}
        }
    }
}

#[cfg(test)]
#[test]
fn splash_cues_wait_for_ready() {
    let runtime = blackbox_feng::Runtime::new();
    let package = blackbox_feng::PackageId(0);
    let mut splash = Splash::default();
    assert_eq!(splash.sound_trigger(&runtime, package, PAD_ACCEPT, Some(4)), None);
    splash.allow_continue = true;
    assert_eq!(splash.sound_trigger(&runtime, package, PAD_ACCEPT, Some(4)), Some(4));
}

#[cfg(test)]
#[test]
fn a_look_with_its_own_title_screen_gets_the_prompt_once_the_button_is_taken() {
    let mut splash = Splash { listed: true, ..Splash::default() };
    let page = splash.list(&UiAssets::empty()).expect("a page");
    assert_eq!((page.entries.len(), page.entries[page.selected].icon.is_some()), (2, true));
    splash.allow_continue = true;
    let page = splash.list(&UiAssets::empty()).expect("a page");
    assert_eq!(page.entries[page.selected].icon, None, "the prompt");
    assert!(Splash::default().list(&UiAssets::empty()).is_none());
}

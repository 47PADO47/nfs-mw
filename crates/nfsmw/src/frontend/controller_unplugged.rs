//! A lost pad pauses driving and shows the installed notice until Start is released.
//! See docs/specs/controller-unplugged.md.
use blackbox_feng::{ids::PAD_START_RELEASED, runtime::pad};

use super::logic::{Command, Cx, ScreenLogic};
use crate::ui::Text;

pub(super) const PACKAGE: &str = "ControllerUnplugged.fng";
const PROMPT: u32 = 0xB244_CF71;
const REMOVED: u32 = 0x54EE_FEC2;

pub(super) struct Unplugged {
    seat: usize,
    closing: bool,
}

impl Unplugged {
    pub(super) fn new(seat: usize) -> Self {
        Self { seat, closing: false }
    }

    fn dismiss(&mut self, cx: &mut Cx) {
        if !std::mem::replace(&mut self.closing, true) {
            cx.send(Command::Pop);
        }
    }
}

impl ScreenLogic for Unplugged {
    fn start(&mut self, cx: &mut Cx) {
        if let Some(message) = Text::Game(REMOVED).resolve() {
            cx.text_object(PROMPT, &message.replace("%d", &(self.seat + 1).to_string()));
        }
    }

    fn covers_screens(&self) -> bool {
        true
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        if message == PAD_START_RELEASED {
            self.dismiss(cx);
        }
    }

    fn pad_pressed(&mut self, cx: &mut Cx, buttons: u32) {
        // Keep the pause menu reachable if the lost device cannot reconnect.
        if buttons & pad::BACK != 0 {
            self.dismiss(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::ids::screen::PAUSE_MENU;
    use crate::frontend::logic::{Args, Env};
    use crate::frontend::screens::Screens;
    use crate::settings::{Partial, Settings, test_caps};
    use crate::ui::{Catalog, SCREEN_FILES, UiAssets};
    use std::sync::Arc;

    #[test]
    #[ignore = "requires installed controller notice and language table"]
    fn installed_controller_notice_shows_the_seat_and_waits_for_start_release() {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        crate::i18n::start(&dir, None);
        let assets = Arc::new(UiAssets::load(&dir).unwrap());
        let mut screens = Screens::new(Catalog::load(&dir, &SCREEN_FILES), assets);
        let mut settings = Settings::from(Partial::default());
        let mut changed = Partial::default();
        let mut env = Env { settings: &mut settings, changed: &mut changed, caps: test_caps::native(), mods: None };
        screens.set_in_game();
        screens.open(PAUSE_MENU, Args { pause: true, ..Args::default() }, true, &mut env);
        for seat in [0, 1] {
            screens.open_with(PACKAGE, Box::new(Unplugged::new(seat)), false, &mut env);
            for _ in 0..60 {
                screens.update(1.0 / 60.0, 0, &mut env);
            }
            assert_eq!(screens.top(), Some(PACKAGE));
            let tree = screens.trees().pop().unwrap();
            let node = tree.nodes.iter().find(|node| node.name_hash == PROMPT).unwrap();
            let prompt = node.text.as_deref().unwrap();
            assert!(node.visible && prompt.contains(&(seat + 1).to_string()) && !prompt.contains("%d"), "{prompt}");
            screens.update(1.0 / 60.0, pad::START, &mut env);
            assert_eq!(screens.top(), Some(PACKAGE));
            screens.update(1.0 / 60.0, 0, &mut env);
            assert_eq!(screens.top(), Some(PAUSE_MENU));
        }
    }
}

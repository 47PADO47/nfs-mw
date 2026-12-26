//! How soon the pages after a chase answer under the Custom look, which does not wait for their unseen packages
//! (`screens/quick.rs`), and that the ticket keeps the time its package takes to come in.

use super::page_times::SOON;
use super::*;
use crate::input::{Bindings, InputDevice};
use crate::settings::UiStyle;
use crate::ui::theme::MenuList;

/// The pad's button that turns a page of the statistics.
const TURN: u32 = pad::BUTTON0 << 4;

fn opened(name: &str) -> Option<Harness> {
    let mut h = Harness::open(name, Args::default())?;
    h.settings.ui_style = UiStyle::Custom;
    let mut env = Env { settings: &mut h.settings, changed: &mut h.changed, caps: test_caps::native(), mods: None };
    h.commands = h.screens.open(name, Args::default(), true, &mut env);
    Some(h)
}

fn list(h: &Harness) -> MenuList {
    let shown = h.screens.presented(&Bindings::default(), InputDevice::Keyboard).pop();
    shown.and_then(|shown| shown.list).expect("the look draws the page")
}

/// The frames until `done`, with `button` down for the first one.
fn frames(h: &mut Harness, button: u32, mut done: impl FnMut(&Harness) -> bool) -> usize {
    for count in 1..=120 {
        h.run(if count == 1 { button } else { 0 }, 1);
        if done(h) {
            return count;
        }
    }
    panic!("two seconds and nothing: {:?}", h.commands);
}

#[test]
fn a_press_on_a_page_after_a_chase_acts_at_once() {
    for name in [screen::MILESTONE_REWARDS, screen::POST_RACE_PURSUIT] {
        let Some(mut h) = opened(name) else { return };
        let up = frames(&mut h, 0, |h| h.screens.listens());
        h.commands.clear();
        let left = frames(&mut h, pad::ACCEPT, |h| !h.commands.is_empty());
        assert!(up <= SOON && left <= SOON, "{name}: it listens after {up} frames and goes on after {left}");
    }
}

#[test]
fn a_page_of_the_statistics_turns_at_once() {
    let Some(mut h) = opened(screen::POST_RACE_PURSUIT) else { return };
    h.wait(0.5);
    for _ in 0..3 {
        let title = list(&h).title;
        let turned = frames(&mut h, TURN, |h| list(h).title != title);
        assert!(turned <= SOON, "{title} turned after {turned} frames");
        h.wait(0.1);
    }
}

#[test]
fn a_press_as_the_ticket_comes_up_pays_nothing() {
    let Some(mut h) = opened(screen::INFRACTIONS) else { return };
    h.run(pad::ACCEPT, 6);
    h.wait(1.0);
    assert!(h.commands.is_empty(), "{:?}", h.commands);
    h.press(pad::ACCEPT);
    assert!(h.commands.iter().any(|c| matches!(c, Command::PayBust { .. })), "{:?}", h.commands);
}

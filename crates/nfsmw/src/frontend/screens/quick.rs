//! From one page to the next in the Custom look **[ours]** (docs/specs/custom-hud/menus.md, "From page to page").
//!
//! The packages stay loaded under the look, unseen, and so do their entrance and leave scripts: half a second each in
//! which the original takes no input. The look draws its own page at once, so nothing on screen explains that wait. Here
//! the scripts of the page on top are run ahead until the page listens, a button held over from the page before is dead
//! until it is let go while the others work, and the last press made in between is kept and carried out.

use super::{Env, Screens};
use crate::frontend::ids::screen::DIALOG;
use crate::frontend::logic::Command;
use crate::ui::theme::{MenuList, MenuStyle, MenuValue};
use blackbox_feng::PackageId;

/// What a page's scripts are run ahead by at a time, and how often in a frame at most: a whole leave in one frame.
const STEP: f32 = 1.0 / 30.0;
const STEPS: usize = 18;
/// How long a page is waited for, scripts run ahead included. One that has not switched its input on by then never does,
/// and takes it as it is.
const LIMIT: f32 = 0.8;
/// How long a press is kept for the page that is coming up.
const KEPT: f32 = 0.4;

pub(super) struct Quick {
    /// The buttons that were down when the page came up, and have been since.
    held_over: u32,
    /// The host's pad of the last frame.
    last: u32,
    /// The last press no page took, and how long ago it was.
    kept: Option<(u32, f32)>,
    /// How long the page on top has not listened.
    waited: f32,
    /// Measures the pages as they were without all this.
    #[cfg(test)]
    pub off: bool,
}

impl Default for Quick {
    /// Nothing is known of the pad before the first frame, so whatever is down on it was pressed somewhere else.
    fn default() -> Self {
        Self {
            held_over: 0,
            last: u32::MAX,
            kept: None,
            waited: 0.0,
            #[cfg(test)]
            off: false,
        }
    }
}

impl Quick {
    /// The last page closed. The pad is not followed until the next one opens.
    pub(super) fn closed(&mut self) {
        (self.held_over, self.last, self.kept) = (0, u32::MAX, None);
    }

    /// A page came up, or came back: the buttons that are down belong to the page before.
    fn page(&mut self, pad: u32) {
        self.held_over |= pad & self.last;
        self.waited = 0.0;
    }

    /// Takes the host's pad of a frame of `dt` seconds and returns what the page on top gets of it: nothing before it
    /// is `ready`, and then also the press that was kept, unless the page is a question (`asks`).
    fn pad(&mut self, dt: f32, pad: u32, ready: bool, asks: bool) -> u32 {
        let pressed = pad & !self.last;
        self.last = pad;
        self.held_over &= pad;
        self.kept = self.kept.map(|(press, age)| (press, age + dt)).filter(|(_, age)| *age <= KEPT && !asks);
        if !ready {
            if pressed != 0 && !asks {
                self.kept = Some((pressed, 0.0));
            }
            self.waited += dt;
            return 0;
        }
        self.waited = 0.0;
        let kept = self.kept.take().map_or(0, |(press, _)| press);
        pad & !self.held_over | kept
    }

    fn gives_up(&self) -> bool {
        self.waited >= LIMIT
    }
}

impl Screens {
    /// Check before freezing the world for a screen which may be absent from an installation.
    pub(in crate::frontend) fn has_package(&self, name: &str) -> bool {
        self.catalog.find(name).is_some()
    }

    fn is_quick(&self, env: &Env) -> bool {
        #[cfg(test)]
        if self.quick.off {
            return false;
        }
        env.custom_look()
    }

    /// Leaves the packages their time under the Custom look too, to measure what it saves.
    #[cfg(test)]
    pub(in crate::frontend) fn wait_for_packages(&mut self, wait: bool) {
        self.quick.off = wait;
    }

    /// The pad the page on top gets this frame, before its directions are turned.
    pub(super) fn gate_pad(&mut self, dt: f32, pad: u32, env: &Env) -> u32 {
        if !self.is_quick(env) {
            if pad == 0 {
                self.await_release = false;
            }
            // Host logic owns pending transitions as well as the package's authored input switches.
            self.give_control();
            return match self.top_accepts_input() {
                true => pad,
                false => 0,
            };
        }
        if std::mem::take(&mut self.await_release) {
            self.quick.page(pad);
        }
        self.give_control();
        let ready = self.listens() || (self.top_accepts_input() && self.quick.gives_up());
        let raw = self.stack.last().is_some_and(|top| top.logic.takes_raw_input());
        let asks = self.top() == Some(DIALOG) || raw || (!ready && self.ends_in_a_choice());
        self.quick.pad(dt, pad, ready, asks)
    }

    /// Whether the page on top takes a press now: its logic does, and its package has switched its input on.
    pub(in crate::frontend) fn listens(&self) -> bool {
        self.top_accepts_input() && self.stack.last().is_some_and(|top| self.runtime.input_enabled(top.id))
    }

    /// Runs the scripts of the page on top ahead while it comes up or leaves, until it listens or asks for something.
    pub(super) fn run_ahead(&mut self, env: &mut Env, commands: &mut Vec<Command>) {
        if !self.is_quick(env) {
            return;
        }
        for _ in 0..STEPS {
            let Some(top) = self.in_between().filter(|_| commands.is_empty() && !self.quick.gives_up()) else { return };
            self.quick.waited += STEP;
            self.runtime.advance(top, STEP);
            let outgoing = self.runtime.take_outgoing();
            self.dispatch_outgoing(outgoing, env, commands);
            self.deliver_tick(top, STEP, env, commands);
        }
    }

    /// Whether the page on top asks for a choice while the player may still be pressing at the car: the ticket after a bust,
    /// and the race a marker on the road offers.
    fn ends_in_a_choice(&self) -> bool {
        let list = self.stack.last().and_then(|top| top.logic.list(&self.assets));
        list.is_some_and(|list| match list.style {
            MenuStyle::Report => has_answers(&list),
            style => style == MenuStyle::Event,
        })
    }

    /// The page on top while it does not listen, when it is one of those a player goes through: the pages that tell
    /// something at their own pace (a photo, a message, the loading screen) keep it, and so does a ticket.
    fn in_between(&self) -> Option<PackageId> {
        let top = self.stack.last().filter(|top| top.logic.vertical() && !top.logic.takes_raw_input())?;
        if self.listens() {
            return None;
        }
        let list = top.logic.list(&self.assets)?;
        let passed = matches!(
            list.style,
            MenuStyle::Main
                | MenuStyle::Sub
                | MenuStyle::Pause
                | MenuStyle::Dialog
                | MenuStyle::Blacklist
                | MenuStyle::Rival
                | MenuStyle::Showroom
                | MenuStyle::Shop
                | MenuStyle::Inbox
                | MenuStyle::Palette
                | MenuStyle::Tracks
                | MenuStyle::RapSheet
        ) || (list.style == MenuStyle::Report && !has_answers(&list));
        passed.then_some(top.id)
    }
}

/// Whether `list` ends in answers to choose from.
fn has_answers(list: &MenuList) -> bool {
    list.entries.iter().any(|entry| matches!(entry.value, MenuValue::Choice { .. }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use blackbox_feng::runtime::pad::{ACCEPT, BACK, DOWN, START};

    const FRAME: f32 = 1.0 / 60.0;

    /// The pad followed since a page came up with nothing held.
    fn opened() -> Quick {
        let mut quick = Quick::default();
        quick.pad(FRAME, 0, true, false);
        quick
    }

    #[test]
    fn what_was_pressed_in_the_game_does_not_reach_the_first_page() {
        let mut quick = opened();
        quick.closed();
        quick.page(START);
        assert_eq!(quick.pad(FRAME, START, true, false), 0);
        quick.pad(FRAME, 0, true, false);
        assert_eq!(quick.pad(FRAME, START, true, false), START);
    }

    #[test]
    fn a_held_button_is_dead_until_it_is_let_go_and_the_others_work() {
        let mut quick = opened();
        assert_eq!(quick.pad(FRAME, ACCEPT, true, false), ACCEPT);
        quick.page(ACCEPT);
        assert_eq!(quick.pad(FRAME, ACCEPT, true, false), 0, "the press that opened the page");
        assert_eq!(quick.pad(FRAME, ACCEPT | DOWN, true, false), DOWN);
        assert_eq!(quick.pad(FRAME, DOWN, true, false), DOWN, "a held direction goes on");
        assert_eq!(quick.pad(FRAME, ACCEPT, true, false), ACCEPT, "let go and pressed again");
    }

    #[test]
    fn a_press_in_between_is_carried_out_once() {
        let mut quick = opened();
        assert_eq!(quick.pad(FRAME, BACK, false, false), 0);
        assert_eq!(quick.pad(FRAME, 0, false, false), 0);
        assert_eq!(quick.pad(FRAME, 0, true, false), BACK);
        assert_eq!(quick.pad(FRAME, 0, true, false), 0);
    }

    #[test]
    fn a_press_still_held_over_two_pages_counts_once() {
        let mut quick = opened();
        assert_eq!(quick.pad(FRAME, DOWN, false, false), 0, "pressed while the first page leaves");
        quick.page(DOWN);
        assert_eq!(quick.pad(FRAME, DOWN, true, false), DOWN);
        assert_eq!(quick.pad(FRAME, DOWN, true, false), 0);
    }

    #[test]
    fn a_question_gets_no_press_made_before_it_and_an_old_one_is_forgotten() {
        let mut quick = opened();
        quick.pad(FRAME, ACCEPT, false, false);
        assert_eq!(quick.pad(FRAME, 0, true, true), 0);
        assert_eq!(quick.pad(FRAME, 0, true, false), 0);
        quick.pad(FRAME, ACCEPT, false, false);
        quick.pad(KEPT + FRAME, 0, false, false);
        assert_eq!(quick.pad(FRAME, 0, true, false), 0);
    }
}

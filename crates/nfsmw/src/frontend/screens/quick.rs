//! From one page to the next in the Custom look **[ours]** (docs/specs/custom-hud/menus.md, "From page to page").
//!
//! The packages stay loaded under the look, unseen, and so do their entrance and leave scripts: half a second each in
//! which the original takes no input. The look draws its own page at once, so nothing on screen explains that wait. Here
//! the scripts of the page on top are run ahead until the page listens, a button held over from the page before is dead
//! until it is let go while the others work, and the last press made in between is kept and carried out.
//!
//! The sounds of those scripts come at once with them, but for a sound a script repeats (the ticks of the rows of a chase's
//! statistics): its repeats keep the distance from the first one they were authored with.

use super::{Env, Screens};
use crate::audio::menu::CueNote;
use crate::frontend::ids::screen::DIALOG;
use crate::frontend::logic::{Command, ScreenLogic};
use crate::ui::theme::{MenuList, MenuStyle, MenuValue};
use blackbox_feng::PackageId;
use blackbox_feng::runtime::pad::{DOWN, LEFT, RIGHT, UP};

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
    /// While the scripts are run ahead: how far they are, and each cue heard on the way with when it first was.
    ahead: Option<f32>,
    heard: Vec<(i32, f32)>,
    /// The repeats of a cue that were run ahead over, and how long until each is due.
    repeats: Vec<(f32, i32, CueNote)>,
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
            ahead: None,
            heard: Vec::new(),
            repeats: Vec::new(),
            #[cfg(test)]
            off: false,
        }
    }
}

impl Quick {
    /// The last page closed. The pad is not followed until the next one opens.
    pub(super) fn closed(&mut self) {
        (self.held_over, self.last, self.kept) = (0, u32::MAX, None);
        self.repeats.clear();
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

    /// The buttons that ended what the page was telling: used until they are let go.
    fn used(&mut self, pressed: u32) {
        self.held_over |= pressed;
    }

    /// Plays the cue `id`, or keeps it when it is a repeat in a script that is run ahead.
    pub(super) fn cue(&mut self, id: i32, note: CueNote) {
        let Some(ahead) = self.ahead else { return crate::audio::menu::request_cue(id, note) };
        match self.heard.iter().find(|(heard, _)| *heard == id) {
            Some((_, first)) => self.repeats.push((ahead - first, id, note)),
            None => {
                self.heard.push((id, ahead));
                crate::audio::menu::request_cue(id, note);
            }
        }
    }

    /// Plays the repeats that are due after `dt` more seconds.
    fn play_repeats(&mut self, dt: f32) {
        for (due, id, note) in std::mem::take(&mut self.repeats) {
            match due <= dt {
                true => crate::audio::menu::request_cue(id, note),
                false => self.repeats.push((due - dt, id, note)),
            }
        }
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
        self.quick.play_repeats(dt);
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
        // A page in its own time takes a press to hurry it, whether its package listens or not.
        let hurried = self.stack.last().is_some_and(|top| top.logic.keeps_time());
        let ready = self.listens() || (self.top_accepts_input() && (hurried || self.quick.gives_up()));
        let raw = self.stack.last().is_some_and(|top| top.logic.takes_raw_input());
        let asks = self.top() == Some(DIALOG) || raw || (!ready && self.ends_in_a_choice());
        let got = self.quick.pad(dt, pad, ready, asks);
        let pressed = got & !self.last_pad & !(UP | DOWN | LEFT | RIGHT);
        if pressed == 0 || !self.stack.last_mut().is_some_and(|top| top.logic.hurry()) {
            return got;
        }
        self.quick.used(pressed);
        got & !pressed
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
        for step in 1..=STEPS {
            let Some(top) = self.in_between().filter(|_| commands.is_empty() && !self.quick.gives_up()) else { break };
            self.quick.ahead = Some(step as f32 * STEP);
            self.quick.waited += STEP;
            self.runtime.advance(top, STEP);
            let outgoing = self.runtime.take_outgoing();
            self.dispatch_outgoing(outgoing, env, commands);
            self.deliver_tick(top, STEP, env, commands);
        }
        self.quick.ahead = None;
        self.quick.heard.clear();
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
    /// something at their own pace (a photo, a message, the loading screen, a new rival) keep it, and so does a ticket.
    fn in_between(&self) -> Option<PackageId> {
        let listed = |logic: &dyn ScreenLogic| logic.vertical() && !logic.takes_raw_input() && !logic.keeps_time();
        let top = self.stack.last().filter(|top| listed(top.logic.as_ref()))?;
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
                | MenuStyle::Showcase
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
    use blackbox_feng::runtime::pad::{ACCEPT, BACK, START};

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
    fn the_repeats_of_a_cue_keep_their_distance_and_the_first_is_heard_at_once() {
        let note = || CueNote { screen: String::new(), message: 0, source: "authored", candidate: None, gate: None };
        let played = crate::audio::menu::take;
        let mut quick = opened();
        played();
        for (ahead, id) in [(0.1, 10), (0.1, 110), (0.2, 110), (0.3, 110)] {
            quick.ahead = Some(ahead);
            quick.cue(id, note());
        }
        quick.ahead = None;
        assert_eq!(played(), [10, 110]);
        quick.play_repeats(0.05);
        assert!(played().is_empty());
        quick.play_repeats(0.06);
        assert_eq!(played(), [110]);
        quick.play_repeats(0.1);
        assert_eq!(played(), [110]);
        quick.cue(110, note());
        assert_eq!(played(), [110], "a script at its own pace plays it all");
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

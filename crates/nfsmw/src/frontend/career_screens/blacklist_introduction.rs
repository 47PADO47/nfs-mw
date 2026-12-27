//! How far the introduction of a new rival is, for the look that draws the page itself: the bio of the Blacklist sequence.
//!
//! The package plays the introduction and its sounds. The look has its own picture of it, so all it needs is the time: read
//! off the title, whose scripts run from the start of the introduction to its page of facts.

use super::{BIO_TITLE, Cx};
use crate::frontend::career_screens::RIVAL_BIO_CONTENT;
use crate::ui::theme::rival_intro::{FACTS, NEXT, TOLD};

/// The title's scripts: the words that slam in one by one, the rival's own name and rank, and the page of facts.
const WORDS: u32 = 0x5708_CE2B;
const RIVAL: u32 = 0xE909_1FE0;
const PAGE: u32 = 0x5079_C8F8;
/// When the second of them starts, seconds.
const RIVAL_AT: f32 = 4000.0 / 1200.0;
/// Where a skipped introduction goes on: the facts are nearly all there.
const SKIPPED_TO: f32 = FACTS + 0.45;
/// The script an object stands still in, and the objects of the introduction that the page of facts leaves running, with
/// the sounds they still have to make.
const INIT: u32 = 0x0017_44B3;
const LEFT_RUNNING: [u32; 6] = [0x10_EB8C, 0x10_EDF1, 0x10_EDF7, 0x10_3F87, 0x10_406C, 0x10_405A];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Introduction {
    age: f32,
    skip: Skip,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Skip {
    #[default]
    No,
    Asked,
    Done,
}

impl Introduction {
    /// Seconds since it started.
    pub fn age(&self) -> f32 {
        self.age
    }

    /// Whether everything is on the page.
    pub fn is_told(&self) -> bool {
        self.age >= TOLD
    }

    /// The player pressed on: the facts come at once. False when they are there already, so the press leaves the page.
    /// A press before there is anything to skip was meant for the film before it, and does nothing.
    pub fn hurry(&mut self) -> bool {
        if self.age >= SKIPPED_TO || self.skip == Skip::Done {
            return false;
        }
        if self.age >= NEXT {
            self.skip = Skip::Asked;
        }
        true
    }

    pub fn tick(&mut self, cx: &mut Cx, dt: f32) {
        if self.skip == Skip::Asked {
            self.skip = Skip::Done;
            self.age = SKIPPED_TO;
            return show_page(cx);
        }
        let title = cx.object(BIO_TITLE).and_then(|title| cx.rt.script_clock(title));
        let on = self.age + dt;
        self.age = match title {
            Some((WORDS, secs)) if self.skip == Skip::No => secs,
            Some((RIVAL, secs)) if self.skip == Skip::No => RIVAL_AT + secs,
            Some((PAGE, _)) => on.max(FACTS),
            _ => on,
        };
    }
}

/// The package's own page of facts, as at the end of the introduction, and nothing of the introduction left to be heard.
fn show_page(cx: &mut Cx) {
    for guid in LEFT_RUNNING {
        if let Some(object) = cx.rt.find_guid(cx.package, guid) {
            cx.rt.run_script(object, INIT);
        }
    }
    cx.rt.post_to_package(cx.package, RIVAL_BIO_CONTENT);
    cx.rt.set_input_enabled(cx.package, true);
}

#[cfg(test)]
#[path = "blacklist_introduction_tests.rs"]
mod tests;

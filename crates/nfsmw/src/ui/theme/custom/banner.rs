//! The `Banner` slot of the Custom HUD (`docs/specs/custom-hud/layout.md` section 3): the transient cards, each where
//! its zone is.
//!
//! - **Top-left column**: the race's intro card during the intro (with the Advanced preset; the original has none); otherwise the discovery chips (`free_roam/chips.rs`).
//! - **Bottom centre**: the entry prompt of the place the car stands in.
//! - **Upper third, top-centre**: the countdown (`race/intro.rs`), the escape and busted cards (`pursuit/end_card.rs`), or
//!   the card of a cop car wrecked (`pursuit/takedown.rs`) or of a speed camera (`camera_card.rs`).
//! - **Top centre**: the calls (`calls.rs`), the lines the HUD package's message group and the world's egui card showed.
//!
//! A race's message card (`message_card.rs`) takes the whole window and stands alone.
//!
//! Under Custom the world leaves its egui cards out (`hud/cards.rs`), so this is where the player reads them. Nothing
//! shows while the HUD is hidden.

use blackbox_ui::{Component, DrawList, LayoutCx, Rect};

use super::calls::{self, Calls};
use super::camera_card;
use super::feed::{CustomFeed, CustomFeedCell};
use super::free_roam::chips;
use super::map::cue;
use super::memory::Frame;
use super::message_card;
use super::mode::{Detail, HudMode};
use super::parts::{Drawn, Parts};
use super::pursuit::{end_card, takedown};
use super::race::intro::{GO_LEAVES, countdown, go_leaves, intro_card};
use super::strike;
use super::tokens::Motion;

/// The Custom `Banner` component.
pub struct Banner {
    feed: CustomFeedCell,
    drawn: Drawn,
}

impl Banner {
    pub fn new(feed: CustomFeedCell) -> Self {
        Self { feed, drawn: Drawn::default() }
    }
}

impl Component for Banner {
    /// The cards place themselves in the HUD's frame, not in `bounds`.
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        let feed = self.feed.get();
        self.drawn = match feed.card_age {
            Some(age) => message_card::draw(&feed, age, cx),
            None => {
                let frame = self.feed.memory().frame(&feed);
                self.feed.memory().calls(|calls| draw(&feed, &frame, calls, cx))
            }
        };
    }

    fn build(&self, out: &mut DrawList) {
        self.drawn.build(out);
    }
}

/// The cards of the frame.
fn draw(feed: &CustomFeed, frame: &Frame, calls: &Calls, cx: &LayoutCx<'_>) -> Drawn {
    if frame.mode() == HudMode::Hidden {
        return Drawn::default();
    }
    let motion = Motion::for_settings(&feed.settings);
    let hud = &feed.hud;
    // The original's drag package keeps its messages up through the Speedbreaker; the other one fades them with the rest.
    let hud_box = match hud.drag {
        true => feed.frame().with_shown(1.0),
        false => feed.frame(),
    };
    let mut parts = Parts::new(cx, hud_box, &feed.settings);
    let count = hud.road_count.or_else(|| hud.race.and_then(|race| race.count));
    // The top-left column: the intro card until the countdown starts, else the discovery chips.
    let introduced = frame.mode() == HudMode::RaceIntro && count.is_none();
    let intro =
        hud.context.race_intro.as_ref().filter(|_| introduced && Detail::of(&feed.settings) == Detail::Advanced);
    match intro {
        Some(intro) => {
            parts.fade(frame.opacity(|mode| mode == HudMode::RaceIntro, &motion));
            intro_card(&mut parts, intro, cue::taken(feed), frame.clock.age(frame.now), &motion);
        }
        None => chips::draw(&mut parts, feed, frame, &motion),
    }
    chips::caption(&mut parts, feed, frame, &motion);
    chips::entry(&mut parts, feed, frame, &motion);
    chips::letter(&mut parts, feed, frame, &motion);
    // The upper third: the countdown, or the end of a chase.
    if let Some(step) = count {
        parts.fade(1.0);
        let age = frame.marks.count.map_or(0.0, |mark| frame.age(mark.since));
        countdown(&mut parts, step, age, &motion);
    } else if let Some(gone) = frame.marks.go_gone.map(|gone| frame.age(gone)).filter(|gone| *gone < GO_LEAVES) {
        parts.fade(1.0);
        go_leaves(&mut parts, gone, &motion);
    }
    let end = hud.context.pursuit_end.as_ref().filter(|_| count.is_none());
    if let Some((end, kind)) = end.and_then(|end| end_card::end_kind(end, hud.busted_overlay).map(|kind| (end, kind))) {
        parts.fade(end_card::card_stand(end.since_end, &motion).opacity);
        let total = hud.total_bounty.or(hud.career_bounty).filter(|_| !hud.score_hidden);
        let bounty = end_card::Bounty { earned: frame.marks.chase_bounty, total };
        end_card::draw(&mut parts, end, kind, bounty, &motion);
    }
    if count.is_none() && end.is_none() {
        strikes(&mut parts, feed, frame, &motion);
    }
    calls::draw(&mut parts, feed, frame, calls, &motion);
    parts.finish()
}

/// The card of a speed camera or of a cop car wrecked: of the later one, when both are up.
fn strikes(parts: &mut Parts<'_>, feed: &CustomFeed, frame: &Frame, motion: &Motion) {
    let wreck = feed.hud.message.as_ref().and_then(|message| message.wreck.as_ref()).zip(frame.marks.takedown);
    let shot = frame.marks.shot.filter(|shot| shot.up(frame.now));
    if let Some(shot) = shot.filter(|shot| wreck.is_none_or(|(_, hit)| shot.since >= hit.since)) {
        let middle = strike::middle(feed, camera_card::HEIGHT);
        camera_card::draw(parts, &shot, frame.age(shot.since), (middle, feed.units), motion);
        return;
    }
    if let Some((wreck, hit)) = wreck {
        let middle = strike::middle(feed, takedown::HEIGHT);
        takedown::draw(parts, wreck, (hit, frame.age(hit.since)), middle, motion);
    }
}

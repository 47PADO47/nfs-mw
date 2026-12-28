//! The end of a chase in the `Banner` slot (`docs/specs/custom-hud/pursuit.md` section 2): an escape card for
//! [`CARD_SECS`] (`ESCAPED`, the chase's length and the cops wrecked, in `success`), then the layout goes back to free
//! roam. A busted chase gets a short `BUSTED` card only where the bust flow leaves room for it: while the busted overlay
//! is up the overlay is the screen, so no card. The timing is the world's end card's (`PursuitEndCard::since_end`).
//! In career mode the escape card adds the bounty the chase earned (its pending points as last seen while it ran,
//! `Marks::chase_bounty`).

use blackbox_pursuit::EndReason;
use blackbox_ui::{DEFAULT_Z, Rect};

use super::super::arrive::{self, Stand, stand};
use super::super::layout::Anchor;
use super::super::parts::{Parts, centred, edges};
use super::super::race::intro::COUNT_DOWN;
use super::super::shape::{Shape, ease_out};
use super::super::text::Label;
use super::super::tokens::{Motion, keys};
use super::super::words::{clock, grouped};
use crate::hud::PursuitEndCard;
use crate::i18n::t;

/// How long the card stays, seconds after the chase ended.
pub const CARD_SECS: f32 = 3.0;
/// The card at scale 1: its size, the title's share of the height, and the text sizes; and how much larger the title
/// starts before it stamps down.
const CARD: (f32, f32) = (390.0, 58.0);
const TITLE_SHARE: f32 = 0.7;
const TITLE_SIZE: f32 = 42.0;
const LINE_SIZE: f32 = 12.0;
const TITLE_GROWTH: f32 = 0.5;

/// The bounty the escape card says, in career mode: what the chase earned, and the career's whole bounty with it, which the
/// original flashes as its `TOTAL BOUNTY`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bounty {
    pub earned: Option<u32>,
    pub total: Option<u32>,
}

/// How the chase ended, as the card says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndKind {
    Escaped,
    Busted,
}

/// The card the end `end` calls for now, if any: within [`CARD_SECS`] of the end, and for a bust only while the busted
/// overlay is not up.
pub fn end_kind(end: &PursuitEndCard, busted_overlay: bool) -> Option<EndKind> {
    if !(0.0..CARD_SECS).contains(&end.since_end) {
        return None;
    }
    match end.reason {
        EndReason::Evaded => Some(EndKind::Escaped),
        EndReason::Busted if !busted_overlay => Some(EndKind::Busted),
        EndReason::Busted | EndReason::None => None,
    }
}

/// How the card stands at `since_end`: it comes and goes as every message does.
pub fn card_stand(since_end: f32, motion: &Motion) -> Stand {
    stand(since_end, CARD_SECS - since_end, motion)
}

/// Draws the card for `end` in the upper third, where the countdown would be: the word stamped on a panel, and the
/// chase in one line under it.
pub fn draw(parts: &mut Parts<'_>, end: &PursuitEndCard, kind: EndKind, bounty: Bounty, motion: &Motion) {
    let (key, title) = match kind {
        EndKind::Escaped => (keys::SUCCESS, t!("hud-pursuit-escaped-card")),
        EndKind::Busted => (keys::DANGER, t!("hud-pursuit-busted-card")),
    };
    let t = ease_out(end.since_end, motion.pulse);
    let grow = match motion.pulse_moves {
        true => 1.0 + TITLE_GROWTH * (1.0 - t),
        false => 1.0,
    };
    let stand = card_stand(end.since_end, motion);
    let whole = parts.place(Anchor::TopCentre, (0.0, COUNT_DOWN - CARD.1 / 2.0), CARD);
    let band = Rect { w: whole.w * stand.open, ..whole };
    parts.band(band, key);
    let glow = parts.colour(key, 0.08 + 0.4 * (1.0 - t));
    parts.shape(Shape::new().light((band.x, band.y), (0.3 * whole.w, 1.4 * whole.h), glow));
    let split = match kind {
        EndKind::Escaped => band.min_y() + TITLE_SHARE * band.h,
        EndKind::Busted => band.max_y(),
    };
    let title = Label::stencil(title.to_uppercase(), TITLE_SIZE * grow).colour(key).justify(centred());
    let words = stand.words;
    parts.dim(words, |parts| parts.text(title, edges(band.min_x(), band.min_y(), band.max_x(), split)));
    if let Some(run) = stand.light {
        arrive::light(parts, band, run, DEFAULT_Z);
    }
    if kind != EndKind::Escaped {
        return;
    }
    let line = Label::label(escape_line(end, bounty), LINE_SIZE).justify(centred());
    let line = parts.fitted(line, 0.92 * whole.w);
    let under = split + (stand.rise - 2.0) * parts.scale();
    parts.dim(words, |parts| parts.text(line, edges(band.min_x(), under, band.max_x(), band.max_y())));
}

/// The escape card's second line: the chase's length, the cops wrecked and, in career mode, the bounty.
pub fn escape_line(end: &PursuitEndCard, bounty: Bounty) -> String {
    let mut parts = vec![clock(end.secs), t!("hud-pursuit-cops-wrecked", n = end.cops_destroyed)];
    parts.extend(bounty.earned.map(|bounty| t!("hud-pursuit-bounty-earned", bounty = grouped(bounty))));
    parts.extend(bounty.total.map(|bounty| t!("hud-pursuit-bounty-total", bounty = grouped(bounty))));
    parts.join("   ")
}

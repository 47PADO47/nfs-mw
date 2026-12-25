//! The feedback lane's chip, just above the drive cluster at the bottom right (`docs/specs/custom-hud/layout.md`
//! section 3, `feedback.md` section 1): what the player just earned, as a small card with the chip's icon and its text.
//! The bounty delta is in the numeric face, in `success`; a near miss counts its repeats (`×3`).
//!
//! The chip rises into place over `slide` and fades in over `fade_in`, then fades out over `fade_out` before it goes;
//! motion reduction leaves the fades only. A repeat folded into it keeps its age, so its entry does not replay.

use blackbox_ui::Rect;

use super::super::cluster;
use super::super::feed::{ChipView, CustomFeed};
use super::super::layout::{Anchor, HudBox};
use super::super::parts::{Card, Parts, left, right};
use super::super::shape::ease_out;
use super::super::text::{Label, size};
use super::super::tokens::{Motion, keys, ramp};
use super::icon::icon;
use super::stack::icon_rect;
use crate::hud::ChipKind;
use crate::hud::HudState;
use crate::settings::hud::HudSettings;

/// The room between the cluster and the chip, and the chip's size, at scale 1.
pub const LANE_GAP: f32 = 8.0;
pub const CHIP_WIDTH: f32 = 140.0;
pub const CHIP_HEIGHT: f32 = 21.0;
const TAB: f32 = 22.0;
const TEXT_SIZE: f32 = 13.0;

const Z: f32 = 0.42;

/// The chip's rectangle when it is in place (canvas units): over the cluster of the frame `hud` as `settings` size it.
pub fn rect(frame: &HudBox, hud: &HudState, settings: &HudSettings) -> Rect {
    let cluster = cluster::height(hud, settings);
    frame.place(Anchor::BottomRight, (0.0, -(cluster + LANE_GAP)), (CHIP_WIDTH, CHIP_HEIGHT * settings.text_size))
}

/// How much of the HUD's opacity the chip has: its entry and exit fades.
pub fn fade(chip: &ChipView, motion: Motion) -> f32 {
    ramp(chip.age, motion.fade_in) * ramp(chip.remaining, motion.fade_out)
}

/// How far below its place the chip is, `age` seconds after it came up, at HUD scale `s`: 0 with motion reduction.
pub fn rise(age: f32, motion: Motion, s: f32) -> f32 {
    (1.0 - ease_out(age, motion.slide)) * motion.slide_distance * s
}

/// Adds the frame's chip, if there is one.
pub fn draw(parts: &mut Parts<'_>, chip: Option<&ChipView>, feed: &CustomFeed, motion: Motion) {
    let Some(chip) = chip else { return };
    let fade = fade(chip, motion);
    if fade <= 0.0 {
        return;
    }
    parts.fade(fade);
    let s = parts.scale();
    let place = rect(&feed.frame(), &feed.hud, &feed.settings);
    let place = Rect { y: place.y + rise(chip.age, motion, s), ..place };
    let faces = parts.card(place, Card { tab: TAB, key: keys::ACCENT, solid: false, z: Z });
    let ink = parts.colour(faces.icon, 1.0);
    parts.push(icon(chip.icon, icon_rect(faces.tab, s), ink, Z));
    let label = match chip.kind {
        ChipKind::Bounty => Label::stencil(chip.text.clone(), TEXT_SIZE),
        _ => Label::display(chip.text.to_uppercase(), TEXT_SIZE),
    };
    let mut room = faces.text.w;
    if chip.count > 1 {
        let count = crate::i18n::t!("hud-notify-count", count = chip.count);
        let label = Label::numeric(count, size::NOTIFICATION_TITLE).colour(keys::ACCENT).justify(right()).z(Z);
        room -= parts.width(&label) + 4.0 * s;
        parts.text(label, faces.text);
    }
    let label = parts.fitted(label.justify(left()).z(Z), room);
    parts.text(label, faces.text);
}

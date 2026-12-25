//! The arrest: the police camera's picture over a stopped car, with the HUD hidden under it as the arrest scene hides it.

use blackbox_feng::fe_hash_upper;

use super::common::car;
use crate::hud::{ChaseSummary, HudState};

/// The frame on which the scene fires the camera's flash.
pub const FLASH_FRAME: u64 = 240;

/// The camera of the arrest that ends a long, costly chase, its flash fired on [`FLASH_FRAME`].
pub fn busted(frame: u64, viewport: [f32; 2]) -> HudState {
    let summary = ChaseSummary {
        secs: 421.0,
        cops_damaged: 9,
        cops_destroyed: 1,
        roadblocks_dodged: 1,
        spike_strips_dodged: 0,
        cost_to_state: 84_250,
        infractions: 5,
    };
    HudState {
        visible: false,
        busted_overlay: true,
        busted_summary: Some(summary),
        busted_overlay_cue: (frame >= FLASH_FRAME).then(|| (fe_hash_upper("FLASHTRIGGER"), 1)),
        ..car(0.0, 1, 900.0, viewport)
    }
}

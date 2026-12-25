//! The pursuit layout (`docs/specs/custom-hud/pursuit.md` section 2), driven by the explicit pursuit phase, never by
//! the heat or the presence of a cop.
//!
//! - [`model`]: what the panel shows per phase, detail level and `[custom_hud] pursuit_info`.
//! - [`panel`]: the panel (slot `PursuitMeter`), and the compact strip under the leaderboard in a race.
//! - [`goals`]: the milestones the chase counts for, on a plate under the panel; [`goal_track`] remembers which one is in
//!   the light and what just changed.
//! - [`meter`]: busted or away, at the bottom centre.
//! - [`end_card`]: the escape and busted cards (drawn in the `Banner` slot).
//! - [`takedown`]: the card of a cop car wrecked (in the `Banner` slot too).
//!
//! The bounty is folded into the panel, so the `BountyRow` slot draws the free-roam extras instead; the `PoliceRadar`
//! slot draws nothing, since the map and the edge arrows show what the player can know of the police.

pub mod end_card;
pub mod goal_track;
mod goals;
mod meter;
pub mod model;
mod panel;
pub mod takedown;
#[cfg(test)]
mod tests;

pub use panel::PursuitPanel;

//! The pursuit layout (`docs/specs/custom-hud/pursuit.md` section 2), driven by the explicit pursuit phase, never by
//! the heat or the presence of a cop.
//!
//! - [`model`]: what the panel shows per phase, detail level and `[custom_hud] pursuit_info`.
//! - [`panel`]: the panel (slot `PursuitMeter`). Nothing of a chase's board shows in a race that is not a pursuit event.
//! - [`goals`]: the milestones the chase counts for, on a plate under the panel; [`goal_track`] remembers which one is in
//!   the light and what just changed.
//! - [`meter`]: busted or away, at the bottom centre.
//! - [`backup`]: how long the backup the police called still takes, on top of the meter.
//! - [`end_card`]: the escape and busted cards (drawn in the `Banner` slot).
//! - [`parting`]: the panel and the meter fade out when the chase is over.
//! - [`takedown`]: the card of a cop car wrecked (in the `Banner` slot too; `custom/strike.rs`).
//!
//! The bounty is folded into the panel, so the `BountyRow` slot draws the free-roam extras instead. The
//! `PoliceRadar` slot has the detector (`custom/radar.rs`), which is quiet in a chase.

pub mod backup;
pub mod end_card;
pub mod goal_track;
mod goals;
mod meter;
pub mod model;
mod panel;
pub mod parting;
pub mod takedown;
#[cfg(test)]
mod tests;

pub use panel::PursuitPanel;

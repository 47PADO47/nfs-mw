//! Free roam (`docs/specs/custom-hud/modes.md` section 2): the smallest amount of persistent information. Beside the
//! cluster and the map, free roam adds only what the moment calls for, in the top-left column:
//!
//! - [`discovery`]: which places near the car are announced, never twice;
//! - [`chips`]: the discovery chips and the entry card with the live Interact binding (drawn in the `Banner` slot);
//! - [`extras`]: the optional cash and bounty line (`[custom_hud] free_roam_extras`, the `BountyRow` slot).

pub mod chips;
pub mod discovery;
mod extras;
#[cfg(test)]
mod tests;

pub use extras::Extras;

/// The extras line's height at scale 1, and the gap under it and under a chip.
pub const EXTRAS_HEIGHT: f32 = 20.0;
pub const GAP: f32 = 8.0;

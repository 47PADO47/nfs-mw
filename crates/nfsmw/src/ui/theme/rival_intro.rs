//! When the parts of a new rival's introduction come, in seconds from its start: the times of the game's own page, whose
//! sounds go with them (`docs/specs/custom-hud/menus.md`, "A new rival").

/// The rival's picture comes out of the dark.
pub const PICTURE: f32 = 0.38;
/// "Next rival" and the rank hit the screen, each on its sound, and are whipped away again.
pub const NEXT: f32 = 0.80;
pub const LIST: f32 = 1.08;
pub const NEXT_GOES: f32 = 3.42;
pub const LIST_GOES: f32 = 3.58;
/// The rival is lit, on the splash of paint.
pub const LIT: f32 = 4.15;
/// The page's title hits, the name sweeps in, and the rival's tag is sprayed.
pub const TITLE: f32 = 4.42;
pub const NAME: f32 = 4.58;
pub const TAG: f32 = 4.78;
/// The name makes room, on its sound, and the facts come in.
pub const ROOM: f32 = 9_500.0 / 1200.0;
pub const FACTS: f32 = 10_000.0 / 1200.0;
/// Everything is there.
pub const TOLD: f32 = FACTS + 1.0;

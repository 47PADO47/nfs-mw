//! Custom fonts: FEng fonts a player supplies in a folder, chosen per resolution tier. The rules are in
//! `docs/specs/custom-fonts.md`. The files are read by the settings' folder (`settings/custom_fonts.rs`); the font
//! and texture parsers are the shared ones. [`look`] makes the Custom look's stand-ins for the stock fonts.

mod folder;
pub mod look;
mod set;
pub mod tier;

pub use folder::scan;
pub use set::CustomFontSet;

//! The Custom look's own faces, bundled under the SIL Open Font License (`assets/fonts/README.md`): Saira for everything
//! that is read, and Saira Stencil One for what is glanced at (the speed, the place, a title, a short call). One family, so
//! the two sit together; the stencil's cuts give the big figures the look of something sprayed on a car door.
//!
//! They hold Latin letters only. A string with other letters is drawn in the system's font for the role (`super::font`).

use ab_glyph::{FontArc, FontVec, VariableFont};

use super::{Axis, Role};

const SAIRA: &[u8] = include_bytes!("../../../../../assets/fonts/saira.ttf");
const STENCIL: &[u8] = include_bytes!("../../../../../assets/fonts/saira-stencil-one.ttf");

/// How wide and how heavy Saira is set in each role.
const NUMERIC: &[Axis] = &[(*b"wdth", 87.5), (*b"wght", 700.0)];
const LABEL: &[Axis] = &[(*b"wdth", 87.5), (*b"wght", 520.0)];
const LABEL_WIDE: &[Axis] = &[(*b"wdth", 95.0), (*b"wght", 620.0)];
const DISPLAY: &[Axis] = &[(*b"wdth", 87.5), (*b"wght", 800.0)];

/// The file and the axes of `role`.
fn source(role: Role) -> (&'static [u8], &'static [Axis]) {
    match role {
        Role::Numeric => (SAIRA, NUMERIC),
        Role::Label => (SAIRA, LABEL),
        Role::LabelWide => (SAIRA, LABEL_WIDE),
        Role::Display => (SAIRA, DISPLAY),
        Role::DisplayNumeric => (STENCIL, &[]),
    }
}

/// The bundled face of `role`, with its axes set.
pub fn load(role: Role) -> Option<FontArc> {
    let (bytes, axes) = source(role);
    let mut font = FontVec::try_from_vec(bytes.to_vec()).ok()?;
    for (axis, value) in axes {
        font.set_variation(axis, *value);
    }
    Some(FontArc::from(font))
}

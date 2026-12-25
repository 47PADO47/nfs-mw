//! The font files tried on Windows. Bahnschrift, shipped with Windows 10 and later, is a variable DIN face with a width
//! axis (`wdth`, 75 to 100) and a weight axis (`wght`, 300 to 700), so one file gives every role its own instance. Older
//! systems fall back to Arial Narrow for numbers (when installed) and to Segoe UI.

use std::path::Path;

use super::{Axis, Candidate};

/// Bahnschrift for numbers: condensed and bold.
pub const NUMERIC_AXES: &[Axis] = &[(*b"wdth", 75.0), (*b"wght", 650.0)];
/// Bahnschrift for labels: condensed, medium.
pub const LABEL_AXES: &[Axis] = &[(*b"wdth", 80.0), (*b"wght", 480.0)];
/// Bahnschrift for spaced captions: semi-condensed, semi-bold.
pub const LABEL_WIDE_AXES: &[Axis] = &[(*b"wdth", 87.5), (*b"wght", 600.0)];
/// Bahnschrift for titles and calls: condensed, at its heaviest.
pub const DISPLAY_AXES: &[Axis] = &[(*b"wdth", 75.0), (*b"wght", 700.0)];

/// Bahnschrift for the big numbers: its normal width, at its heaviest.
pub const DISPLAY_NUMERIC_AXES: &[Axis] = &[(*b"wdth", 100.0), (*b"wght", 700.0)];

/// The candidates of each role, in `Role::ALL` order, in the font folder `fonts`.
pub fn candidates(fonts: &Path) -> [Vec<Candidate>; 5] {
    let bahnschrift = |axes: &'static [Axis]| Candidate::new(fonts.join("bahnschrift.ttf"), 0, axes);
    let file = |name: &str| Candidate::new(fonts.join(name), 0, &[]);
    [
        vec![bahnschrift(NUMERIC_AXES), file("arialnb.ttf"), file("arialn.ttf"), file("segoeuib.ttf")],
        vec![bahnschrift(LABEL_AXES), file("segoeui.ttf")],
        vec![bahnschrift(LABEL_WIDE_AXES), file("segoeui.ttf")],
        vec![bahnschrift(DISPLAY_AXES), file("impact.ttf"), file("arialnb.ttf"), file("segoeuib.ttf")],
        vec![bahnschrift(DISPLAY_NUMERIC_AXES), file("arialbd.ttf"), file("segoeuib.ttf")],
    ]
}

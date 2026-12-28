//! NFS: Carbon (PC). The streaming index has the records of [`super::MOST_WANTED`]; the visible-section tables differ in the
//! boundary record, which has 12 more bytes before the box (`docs/formats/maps.md`).

use super::{BoundaryLayout, MOST_WANTED_VISIBLE, VisibleLayout};

/// Checked on the 642 boundaries and 94 loading sections of `L5RA`.
pub const CARBON_VISIBLE: VisibleLayout = VisibleLayout {
    used_by: "NFS: Carbon (PC)",
    boundary: BoundaryLayout {
        bbox_min: 0x18,
        bbox_max: 0x20,
        centre: 0x28,
        points: 0x30,
        ..MOST_WANTED_VISIBLE.boundary
    },
    ..MOST_WANTED_VISIBLE
};

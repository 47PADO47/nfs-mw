//! The roads of Palmont, Carbon's city in the joined world (`docs/specs/carbon-world.md`), by the stored names of their diffuse
//! textures, and how they look before a mod says otherwise.

use blackbox_gfx::RoadLook;
use blackbox_hash::bstring_hash;

/// Lanes without a line, junction squares and yards.
const ASPHALT: &[u32] = &[
    bstring_hash("TRN_PAVA_NL_01_D"),
    bstring_hash("TRN_PAVA_CLEAN_01_D"),
    bstring_hash("TRN_PAVB_NL_01_D"),
    bstring_hash("TRN_PAV_OLDCRACKED_01_D"),
    bstring_hash("TRN_PAV_DRIFTLINES_02_D"),
    bstring_hash("TRS_PAVA_01_D"),
    bstring_hash("TRS_PAVA_INT_01_D"),
    bstring_hash("TRS_PAVB_INT_01_D"),
];
/// Lines (`_WD`, `_WL`, `_YL`), hazard stripes (`DIAL`), crosswalks (`_PED`) and parking bays.
const MARKING: &[u32] = &[
    bstring_hash("TRN_PAVA_YL_01_D"),
    bstring_hash("TRN_PAVA_WD_01_D"),
    bstring_hash("TRN_PAVA_WL_01_D"),
    bstring_hash("TRN_PAVA_PED_01_D"),
    bstring_hash("TRN_PAVA_WDIAL_01_D"),
    bstring_hash("TRN_PAVA_YDIAL_01_D"),
    bstring_hash("TRN_PAVB_YL_01_D"),
    bstring_hash("TRN_PAVB_WD_01_D"),
    bstring_hash("TRN_PAVB_WD_02_D"),
    bstring_hash("TRN_PAVB_WL_01_D"),
    bstring_hash("TRN_PAVB_PED_01_D"),
    bstring_hash("TRN_PAVB_WDIAL_01_D"),
    bstring_hash("TRN_PAVB_YDIAL_01_D"),
    bstring_hash("TRN_PAVC_YL_01_D"),
    bstring_hash("TRN_CDPAVB_YL_01_D"),
    bstring_hash("TRN_CDPAVB_WD_01_D"),
    bstring_hash("TRN_CDPAVB_WDIAL_01_D"),
    bstring_hash("TRS_PAVPARKING_01_D"),
];
/// The motorways' concrete.
const CONCRETE: &[u32] = &[bstring_hash("TRN_CONCRETEHORIZCUT_NL_01_D"), bstring_hash("TRS_CONCRETEHORIZCUT_INT_01_D")];
/// The same with lines on it.
const CONCRETE_MARKING: &[u32] = &[
    bstring_hash("TRN_CONCRETEHORIZCUT_YL_01_D"),
    bstring_hash("TRN_CONCRETEHORIZCUT_WD_01_D"),
    bstring_hash("TRN_CONCRETEHORIZCUT_WL_01_D"),
    bstring_hash("TRN_CONCRETEHORIZCUT_PED_01_D"),
    bstring_hash("TRN_CONCRETEHORIZCUT_WDIAL_01_D"),
    bstring_hash("TRN_CONCRETEHORIZCUT_YDIAL_01_D"),
    bstring_hash("TRN_CDCONCHORIZCUT_BYBL_01_D"),
    bstring_hash("TRN_CDCONCHORIZCUT_WD_01_D"),
    bstring_hash("TRN_CDCONCHORIZCUT_WDIAL_01_D"),
    bstring_hash("TRN_CDCONC_YL_01_D"),
    bstring_hash("TRN_CDCONC_WD_01_D"),
    bstring_hash("TRN_CDCONC_WDIAL_01_D"),
    bstring_hash("TRN_CDCONC_WLSHOULDER_01_D"),
    bstring_hash("TRN_CDCONC_WLSHOULDER_02_D"),
    bstring_hash("TRN_CONC_YL_01_D"),
    bstring_hash("TRN_CONC_WDIAL_01_D"),
    bstring_hash("TRN_CONC_WLSHOULDER_01_D"),
];

/// Whether the texture `hash` is one of these roads: with paint on it, and of concrete.
pub(super) fn of(hash: u32) -> Option<(bool, bool)> {
    let kinds =
        [(ASPHALT, false, false), (MARKING, true, false), (CONCRETE, false, true), (CONCRETE_MARKING, true, true)];
    kinds.into_iter().find(|(list, ..)| list.contains(&hash)).map(|(_, painted, concrete)| (painted, concrete))
}

/// Where the roads made between the two cities start to look like Palmont's and where they all do, in x: the exit of
/// Rockport's west highway, and the bridge just before Palmont.
const JOIN: [f32; 2] = [-640.0, -3500.0];

/// A city without trees along most of its streets: few leaves, more oil and rubber.
pub(crate) fn look() -> RoadLook {
    let run = JOIN[1] - JOIN[0];
    RoadLook {
        tone: 0.8,
        stains: 1.3,
        skids: 1.5,
        leaves: 0.3,
        join: [1.0 / run, 0.0, -JOIN[0] / run],
        ..RoadLook::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_are_the_ones_the_solids_use() {
        assert_eq!(bstring_hash("TRN_PAVA_YL_01_D"), 0x7c91_e521);
        assert_eq!(of(0x7c91_e521), Some((true, false)), "a yellow line on asphalt");
        assert_eq!(of(0xec25_93fa), Some((true, true)), "a broken line on concrete");
        assert_eq!(of(0xfeb3_4dec), Some((false, false)), "a junction");
        assert_eq!(of(0x20f0_8eab), None, "a sidewalk");
    }

    #[test]
    fn the_way_between_the_cities_goes_from_one_look_to_the_other() {
        let [jx, jy, j0] = look().join;
        let at = |x: f32, y: f32| x * jx + y * jy + j0;
        assert!(at(-577.0, 2679.0) <= 0.0, "Rockport's exit");
        assert!((0.3..0.5).contains(&at(-1804.0, 1239.0)), "the start of the bridge");
        assert!(at(-3662.0, 1387.0) >= 1.0, "Palmont's end of it");
    }
}

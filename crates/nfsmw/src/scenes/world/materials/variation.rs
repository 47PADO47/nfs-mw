//! Which world textures texture variation may break up (`RenderBackend::set_texture_variation`, `docs/specs/texture-variation.md`).
//!
//! Large tiled ground and wall textures repeat every 5–60 m, which reads as a grid on hillsides and long walls. Only named
//! textures qualify; prefixes are not enough, because the same families hold facades, windows, alpha-tested hill
//! silhouettes and one-off props. The treatments:
//!
//! - **Shifted** textures are read at changing offsets. Only pictures without joints, stripes or signs take this: open grass,
//!   earth, cliff faces and plain cracked concrete. A shifted panel joint shows.
//! - **Walls** slide along their length only, so courses, copings and drip lines stay level; a picture with equal panels
//!   slides by whole panels.
//! - **Panels**, one per picture, stay where they are: only their large stains come from elsewhere on the wall.
//! - **Toned** textures keep their picture where it was and only get soft world-anchored patches: sidewalks, roofs, and the
//!   strips that join the shifted ground, so both sides of a join change together.
//!
//! A mod's texture says so itself, with the end of its name (`docs/modding/api-replace.md`, "Texture variation").

use blackbox_gfx::{BlendMode, RainFinish, TextureVariation, VariationAxis, VariationTone};

use VariationAxis::{U, V};

/// Ground read at changing offsets, with the size of the change in repeats. Exact (stored, 23-character) names.
const SHIFTED: [(&str, f32); 13] = [
    ("TRNS_GRASSA_LD_GRASSA_0", 1.0),
    ("TRNS_GRASSB_LD_GRASSB_0", 1.0),
    ("TRNS_GCGRASS_LD_ROUGH_0", 1.0),
    ("TRNS_GRUNGA_LD_GRUNGA_0", 1.0),
    ("TRNS_SANDA_LD_SANDA_01", 1.0),
    ("TRNS_ALL_LF_CLIFFA_01", 1.0),
    ("TRNS_ALL_LF_CLIFFA_02", 1.0),
    ("TRNS_ALL_LF_CLIFFD_01", 1.0),
    ("TRN_ROCKCLIFFA_KT", 1.0),
    ("TRN_OLDCONCRETE_SIMPLE", 1.0),
    ("TRN_DIRTREPEAT", 1.0),
    ("TER_CAMP_GRASS1", 1.5),
    ("TRN_TPARKGRASS1", 1.5),
];

/// Ground with a direction (mown stripes, field bands): offsets only along the longer side.
const ALONG: [(&str, f32); 3] =
    [("TRNS_GCGRASS_LD_FAREWAY", 1.5), ("TRNS_GCGRASS_LX_PUTTING", 1.5), ("TRN_CT_HILLS_FIELDS", 1.0)];

/// Strips and paths that join the ground above, and the slopes with grass over a band of rock: the band must stay where it is.
const GROUND_TONE: [&str; 14] = [
    "TRNS_GRASSA_LC_PAVEMENT",
    "TRNS_GRASSA_LC_PAVA_WL_",
    "TRNS_GRASSA_LE_GRASSA_C",
    "TRNS_GCGRASS_LE_ROUGH_C",
    "TRNS_GCGRASS_LD_ROUGH_S",
    "TRNS_CLIFFD_LE_CLIFFD_G",
    "TRNS_GRASSC_LD_GRASSC_0",
    "TRNS_CLIFFC_LU_01",
    "TRNS_CLIFFC_LU_02",
    "TRNS_ALL_LF_CLIFFD_02",
    "TRNS_SANDA_LD_SANDA_GRA",
    "TRNS_DIRTPATHA_LC_DIRTP",
    "TRNS_DIRTPATHA_LA_DIRTP",
    "TRNS_DIRTPATHA_GRASSA_0",
];

/// Walls that slide along their length: the axis of that length in the picture, the metres over which the offset changes
/// (about four fifths of a repeat) and the equal panels the picture holds (0: none).
const WALLS: [(&str, VariationAxis, f32, u8); 24] = [
    ("ARC_BARRIERDIRTY", U, 5.0, 0),
    ("ARC_BARRIERTYPEFWY_JG", V, 6.0, 0),
    ("ARC_BARRIERTYPEFWY_WH", V, 6.0, 8),
    ("ARC_BRICKWALLOLDA_RB", U, 5.0, 0),
    ("ARC_BRKBLDBTOP", U, 6.0, 0),
    ("ARC_BROWNBRICKWALL", U, 3.0, 0),
    ("ARC_CAMPUS_MB_WALL_CONC", U, 5.0, 0),
    ("ARC_CAMPUS_MBWALL_CONC2", U, 4.0, 4),
    ("ARC_CITYEASTOVERPASS1A", U, 7.0, 0),
    ("ARC_CONCFREEWAY", U, 3.0, 0),
    ("ARC_CONCOLDBTOP_RB", U, 5.0, 0),
    ("ARC_CONCRETE_B_BC", U, 4.5, 0),
    ("ARC_CONCRETE_C_JG", U, 7.0, 0),
    ("ARC_FACTORYBRICK_01", U, 5.0, 0),
    ("ARC_GRUNGCONCWALL_RJ", U, 5.0, 0),
    ("ARC_IP_FDTY_B_RJ", U, 5.0, 0),
    ("ARC_LB_GASNEWWALL", U, 5.0, 2),
    ("ARC_LB_OLDRESWALL", U, 4.0, 0),
    ("ARC_OVERPASS_001", U, 4.0, 0),
    ("ARC_OVERPASS_002", U, 4.0, 0),
    ("ARC_SEWERA_WH", V, 7.5, 4),
    ("ARC_WALLROCK_WINDOW", U, 3.0, 0),
    ("OBJ_BARRIERCONCRETE_07_", U, 4.0, 2),
    ("OBJ_CT_STONEWALL", U, 2.0, 0),
];

/// Pictures of one panel or bay along u, with the metres over which their stains change.
const PANELS: [(&str, f32); 12] = [
    ("ARC_CAMPUS_HERITAGE1_WA", 5.0),
    ("ARC_CAMPUS_HERITAGE3", 5.0),
    ("ARC_CAMPUS_MBWALL_CONC1", 4.0),
    ("ARC_CONCRET_01", 4.0),
    ("ARC_IP_WAREHOUSEL_GH", 5.0),
    ("ARC_OLDCONSA_WALLA_LL", 5.0),
    ("ARC_OVERPASS_003", 3.0),
    ("ARC_OVERPASS_004", 4.0),
    ("ARC_OVERPASS_005", 5.0),
    ("ARC_TUNNEL_PILLARS_JG", 5.0),
    ("OBJ_BARRIERCONCRETE_01", 4.0),
    ("OBJ_STONEWALL_JG", 4.0),
];

/// Sidewalks, courts, old walls and roofs with a picture that must stay in place.
const BUILT_TONE: [&str; 10] = [
    "TRNS_ALL_LZ_SIDEWALKA_0",
    "TRNS_ALL_LZ_SIDEWALKA_D",
    "TRNS_ALL_LZ_SIDEWALKB_0",
    "ARC_COURTGD_02",
    "ARC_SEWERB_WH",
    "ARC_BS_TILES_01",
    "ARC_BS_TILES_02",
    "ARC_WAREHOUSE_ROOF02",
    "ARC_COLONIALHSE2ROOF",
    "OBJ_METALROOFA_LL",
];

/// Parts of names of surfaces that decals never lie on: glass, water, plants and the sky.
const BARE: [&str; 9] = ["WINDOW", "GLASS", "WATER", "FLORA", "TREE", "LEAF", "HEDGE", "BUSH", "SKY"];

/// What the renderer may do to a texture that is uploaded for the world: its variation, the mods' variation map for it
/// whether decals lie on it and how it takes rain. `None` when that is nothing.
pub(crate) fn of_upload(name: &str, blend: BlendMode) -> Option<TextureVariation> {
    use crate::modding::content::surfaces;
    let map = surfaces::map_of(name);
    let decals = surfaces::any_decals() && takes_decals(name, blend);
    let rain = super::rain_finish::of(name);
    let variation = of(name);
    let sheeting = super::signs::sheeting(name);
    if map == 0 && !decals && rain == RainFinish::Porous && sheeting == blackbox_gfx::Sheeting::None {
        return variation;
    }
    Some(TextureVariation { map, decals, rain, sheeting, ..variation.unwrap_or_default() })
}

fn takes_decals(name: &str, blend: BlendMode) -> bool {
    let name = name.to_ascii_uppercase();
    blend == BlendMode::Opaque && !name.starts_with("ORG_") && !BARE.iter().any(|part| name.contains(part))
}

/// How the world texture called `name` varies, or `None` to keep it as authored.
pub(crate) fn of(name: &str) -> Option<TextureVariation> {
    let cell =
        |table: &[(&str, f32)]| table.iter().find(|(known, _)| name.eq_ignore_ascii_case(known)).map(|(_, c)| *c);
    let listed = |table: &[&str]| table.iter().any(|known| name.eq_ignore_ascii_case(known));
    if let Some(cell) = cell(&SHIFTED) {
        return Some(TextureVariation {
            cell,
            axis: VariationAxis::Both,
            tone: VariationTone::Ground,
            ..Default::default()
        });
    }
    if let Some(cell) = cell(&ALONG) {
        return Some(TextureVariation { cell, tone: VariationTone::Ground, ..Default::default() });
    }
    if let Some(&(_, axis, cell, steps)) = WALLS.iter().find(|(known, ..)| name.eq_ignore_ascii_case(known)) {
        return Some(TextureVariation { cell, axis, steps, tone: VariationTone::Built, ..Default::default() });
    }
    if let Some(cell) = cell(&PANELS) {
        let tone = VariationTone::Built;
        return Some(TextureVariation { cell, axis: VariationAxis::U, stains: true, tone, ..Default::default() });
    }
    if listed(&GROUND_TONE) {
        return Some(TextureVariation { tone: VariationTone::Ground, ..Default::default() });
    }
    if listed(&BUILT_TONE) {
        return Some(TextureVariation { tone: VariationTone::Built, ..Default::default() });
    }
    from_mod(name)
}

/// The variation a mod's texture asks for with the end of its name: `~U24` slides along u over 2.4 m, `~V60S4` along v over
/// 6 m by quarters of the picture, `~U40P` moves only the stains.
fn from_mod(name: &str) -> Option<TextureVariation> {
    let (_, ask) = name.rsplit_once('~')?;
    let (axis, ask) = match ask.split_at_checked(1)? {
        ("U", rest) => (VariationAxis::U, rest),
        ("V", rest) => (VariationAxis::V, rest),
        _ => return None,
    };
    let (ask, stains) = ask.strip_suffix('P').map_or((ask, false), |rest| (rest, true));
    let (cell, steps) = match ask.split_once('S') {
        Some((cell, steps)) => (cell, steps.parse().ok().filter(|steps| (2..=15).contains(steps))?),
        None => (ask, 0),
    };
    let cell = f32::from(cell.parse::<u8>().ok().filter(|tenths| (5..=77).contains(tenths))?) / 10.0;
    Some(TextureVariation { cell, axis, steps, stains, tone: VariationTone::Built, ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_ground_shifts_and_strips_and_walls_only_change_tone() {
        let grass = of("TRNS_GRASSA_LD_GRASSA_0").expect("open grass");
        assert!(grass.cell > 0.0 && grass.axis == VariationAxis::Both && grass.tone == VariationTone::Ground);
        let mown = of("TRNS_GCGRASS_LD_FAREWAY").expect("mown stripes");
        assert!(mown.cell > 0.0 && mown.axis == VariationAxis::Longer, "stripes only move along themselves");
        for strip in GROUND_TONE.iter().chain(&BUILT_TONE) {
            let variation = of(strip).expect("listed");
            assert_eq!(variation.cell, 0.0, "{strip} keeps its picture in place");
            assert_ne!(variation.tone, VariationTone::None);
        }
    }

    #[test]
    fn walls_slide_along_their_length_and_single_panels_keep_their_picture() {
        for (name, axis, cell, steps) in WALLS {
            let wall = of(name).expect("listed");
            assert_eq!((wall.axis, wall.cell, wall.steps, wall.stains), (axis, cell, steps, false), "{name}");
            assert!((0.5..=7.75).contains(&cell) && steps <= 15 && steps != 1, "{name}");
        }
        for (name, cell) in PANELS {
            let panel = of(name).expect("listed");
            assert!(panel.stains && panel.steps == 0 && panel.cell == cell, "{name}");
        }
    }

    #[test]
    fn a_mod_texture_asks_with_the_end_of_its_name() {
        let wall = |axis, cell, steps, stains| {
            Some(TextureVariation { cell, axis, steps, stains, tone: VariationTone::Built, ..Default::default() })
        };
        assert_eq!(of("MYMOD_BRICK~U24"), wall(VariationAxis::U, 2.4, 0, false));
        assert_eq!(of("MYMOD_PANEL~V60S4"), wall(VariationAxis::V, 6.0, 4, false));
        assert_eq!(of("MYMOD_BAY~U40P"), wall(VariationAxis::U, 4.0, 0, true));
        for plain in
            ["MYMOD_BRICK", "MYMOD~", "MYMOD~U", "MYMOD~X24", "MYMOD~U4", "MYMOD~U99", "MYMOD~U24S1", "MYMOD~U24_N"]
        {
            assert_eq!(of(plain), None, "{plain}");
        }
    }

    #[test]
    fn facades_silhouettes_and_roads_stay_as_authored() {
        assert_eq!(of("ARC_CONCRETEPOLE_VC"), None, "a prop, not a tiled surface");
        assert_eq!(of("ARC_CAMPUS_MB_TOWER4"), None, "a facade");
        assert_eq!(of("TRN_CT_HILLS2"), None, "an alpha-tested silhouette");
        assert_eq!(of("TRNS_ALL_LB_PAVEMENTA_N"), None, "roads have their own variation");
        assert_eq!(of("ARC_BRICKBLD_BROWN_LZ"), None, "a building atlas");
        assert_eq!(of("ORG_CT_POPLARFLORA"), None);
    }

    #[test]
    fn decals_lie_on_opaque_surfaces_that_are_not_glass_or_plants() {
        assert!(takes_decals("ARC_BROWNBRICKWALL", BlendMode::Opaque));
        assert!(!takes_decals("ARC_BROWNBRICKWALL", BlendMode::AlphaTest));
        assert!(!takes_decals("ARC_WALLROCK_WINDOW", BlendMode::Opaque));
        assert!(!takes_decals("ORG_CT_POPLARFLORA", BlendMode::Opaque));
    }

    #[test]
    fn no_texture_is_listed_twice() {
        let mut names: Vec<&str> = SHIFTED.iter().chain(&ALONG).map(|(name, _)| *name).collect();
        names.extend(GROUND_TONE.iter().chain(&BUILT_TONE));
        names.extend(WALLS.iter().map(|(name, ..)| *name).chain(PANELS.iter().map(|(name, _)| *name)));
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
        assert!(names.iter().all(|name| name.len() <= 23), "stored names are cut at 23 characters");
    }
}

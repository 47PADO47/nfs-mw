//! The walls of the races of Carbon's city (`docs/specs/carbon-races.md`): scenery groups, as Rockport's are. Both games
//! number them from 1 and name them alike, so Carbon's get numbers and names of their own here.

use std::collections::HashMap;

use anyhow::{Context, Result};
use blackbox_hash::bstring_hash;
use blackbox_scenery::{SceneryGroup, layout, read_scenery_groups};

use super::place::{NO_GROUP, OVERRIDES};

/// Added to the number of each of Carbon's groups. Rockport's end well below it.
const GROUPS: u16 = 0x4000;
/// The numbers looked for in Carbon's names `BARRIER_SPLINE_<n>`; its highest is 8,032.
const NAMES: std::ops::Range<u32> = 0..10_000;

/// The number in this world of Carbon's group `own`.
pub fn group(own: u16) -> u16 {
    match own < GROUPS - 1 {
        true => own | GROUPS,
        false => NO_GROUP,
    }
}

/// What the wall Carbon calls `BARRIER_SPLINE_<n>` is called here.
pub fn name(n: u32) -> String {
    format!("BARRIER_SPLINE_PALMONT_{n}")
}

/// The groups of the race walls in Carbon's track file, under this world's names and numbers. Its other groups (the
/// gates round its closed districts among them) stay out, so nothing switches those on.
pub fn read(meta: &[u8]) -> Result<Vec<SceneryGroup>> {
    let groups = read_scenery_groups(meta, &layout::CARBON).context("reading the scenery groups")?;
    let named: HashMap<u32, u32> = NAMES.map(|n| (bstring_hash(&format!("BARRIER_SPLINE_{n}")), n)).collect();
    let walls: Vec<SceneryGroup> =
        groups.into_iter().filter_map(|own| Some(moved(*named.get(&own.hash)?, own))).collect();
    log::info!("Carbon: {} walls of its races", walls.len());
    Ok(walls)
}

fn moved(n: u32, own: SceneryGroup) -> SceneryGroup {
    SceneryGroup {
        hash: bstring_hash(&name(n)),
        number: group(own.number),
        override_indexes: own.override_indexes.iter().map(|index| index | OVERRIDES).collect(),
        ..own
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carbons_groups_keep_out_of_rockports_numbers() {
        assert_eq!(group(3), 0x4003);
        assert_eq!([0x3FFF, 0x7FFF, 0xFFFF].map(group), [NO_GROUP; 3]);
        assert_ne!(group(0x3FFE), NO_GROUP);
    }

    #[test]
    fn a_wall_gets_a_name_a_number_and_overrides_of_its_own() {
        let own = SceneryGroup {
            hash: bstring_hash("BARRIER_SPLINE_12"),
            number: 7,
            flag: 1,
            drive_through: true,
            override_indexes: vec![5, 6],
        };
        let here = moved(12, own.clone());
        assert_eq!(here.hash, bstring_hash("BARRIER_SPLINE_PALMONT_12"));
        assert_ne!(here.hash, own.hash);
        assert_eq!((here.number, here.drive_through), (0x4007, true));
        assert_eq!(here.override_indexes, [0x8005, 0x8006]);
    }
}

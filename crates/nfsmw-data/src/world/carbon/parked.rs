//! Carbon's parked cars as Rockport's. Palmont parks the same three kinds of car as Rockport (`XOs_CarbodyA`,
//! `XOs_CarbodyB`, `XOs_Minivan` against `XO_CarbodyA`, `XO_CarbodyB`, `XO_Minivan`). Given Rockport's names, its
//! models and placements are seated on the ground, take the player's replacement models and look like Rockport's.

use blackbox_hash::bstring_hash;
use blackbox_scenery::ScenerySection;
use blackbox_solid::Solid;

const CARBONS: &str = "XOS_";
const ROCKPORTS: &str = "XO_";
const KINDS: [&str; 3] = ["CARBODYA_", "CARBODYB_", "MINIVAN_"];
/// The letters of the levels of detail in a model's name (`_1B_00` the most detailed).
const LEVELS: [char; 5] = ['A', 'B', 'C', 'D', 'Z'];

/// Rockport's name for Carbon's parked car `name`.
fn rockports(name: &str) -> Option<String> {
    let rest = name.get(CARBONS.len()..)?;
    if !name[..CARBONS.len()].eq_ignore_ascii_case(CARBONS) {
        return None;
    }
    let kind = |k: &&str| rest.get(..k.len()).is_some_and(|p| p.eq_ignore_ascii_case(k));
    KINDS.iter().any(kind).then(|| format!("{ROCKPORTS}{rest}"))
}

/// The hash of `name` as Carbon's file would have stored it: of the upper-case name when `stored` is that.
fn rehash(old: &str, stored: u32, new: &str) -> u32 {
    match stored == bstring_hash(&old.to_ascii_uppercase()) {
        true => bstring_hash(&new.to_ascii_uppercase()),
        false => bstring_hash(new),
    }
}

pub fn solid(solid: &mut Solid) {
    let Some(name) = rockports(&solid.name) else { return };
    solid.name_hash = rehash(&solid.name, solid.name_hash, &name);
    solid.name = name;
}

/// The placements of parked cars, with the keys of every level of detail and of the list of parts renamed. A placed
/// prop with a list of parts is drawn from that list, so one that still names Carbon's model would leave the car
/// invisible, solid and in the reflections only.
pub fn scenery(section: &mut ScenerySection) {
    for info in &mut section.infos {
        let Some(name) = rockports(&info.name) else { continue };
        let Some((stem, _)) = info.name.rsplit_once("_1") else { continue };
        for key in info.solid_keys.iter_mut().filter(|k| **k != 0) {
            let names = LEVELS.iter().flat_map(|l| [*l, l.to_ascii_lowercase()]).map(|l| format!("{stem}_1{l}_00"));
            let level = names
                .into_iter()
                .find(|old| *key == bstring_hash(old) || *key == bstring_hash(&old.to_ascii_uppercase()));
            if let Some(old) = level {
                let new = format!("{ROCKPORTS}{}", &old[CARBONS.len()..]);
                *key = rehash(&old, *key, &new);
            }
        }
        info.hierarchy_hash = rehash(&info.name, info.hierarchy_hash, &name);
        info.name = name;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_three_parked_cars_take_rockports_names() {
        assert_eq!(rockports("XOs_CarbodyA_1b_00").as_deref(), Some("XO_CarbodyA_1b_00"));
        assert_eq!(rockports("XOS_MINIVAN_1C_00").as_deref(), Some("XO_MINIVAN_1C_00"));
        assert_eq!(rockports("XOs_Chair01_1b_00"), None);
        assert_eq!(rockports("XO_CarbodyA_1b_00"), None);
        assert_eq!(rockports("XOs"), None);
    }

    #[test]
    fn a_renamed_model_and_its_placement_still_meet() {
        let old = "XOs_CarbodyB_1b_00";
        let mut info = blackbox_scenery::SceneryInfo {
            name: old.into(),
            solid_keys: vec![bstring_hash("XOS_CARBODYB_1B_00"), bstring_hash("XOS_CARBODYB_1C_00"), 0],
            radius: 3.0,
            hierarchy_hash: bstring_hash("XOS_CARBODYB_1B_00"),
        };
        let mut section =
            ScenerySection { section_number: 0, infos: vec![info.clone()], instances: vec![], override_hooks: vec![] };
        scenery(&mut section);
        info = section.infos.remove(0);
        assert_eq!(info.name, "XO_CarbodyB_1b_00");
        assert_eq!(info.solid_keys, [bstring_hash("XO_CARBODYB_1B_00"), bstring_hash("XO_CARBODYB_1C_00"), 0]);
        assert_eq!(info.hierarchy_hash, bstring_hash("XO_CARBODYB_1B_00"), "it is drawn from Rockport's list of parts");
        assert_eq!(rehash(old, bstring_hash("XOS_CARBODYB_1B_00"), "XO_CarbodyB_1b_00"), info.solid_keys[0]);
    }
}

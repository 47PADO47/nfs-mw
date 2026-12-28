//! How a world texture takes rain, by the words in its name (`docs/specs/enhanced-wet-surfaces.md`, "Scenery"). Concrete,
//! brick, rock and soil are the rule and need no word.

use blackbox_gfx::RainFinish;

/// Water, lights and backdrops.
const NEVER: [&str; 8] = ["NEON", "GLOW", "POND_REFLECTION", "ANM_WATER", "TUNNELLIGHT", "LIGHT_A_MM", "SKY_", "PAN_"];
/// Bark, paving and paths among names that otherwise mean plants.
const EARTH: [&str; 6] = ["TRUNK", "BARK", "PAVE", "PAVA", "PATH", "CLIFF"];
const PLANT: [&str; 13] =
    ["GRASS", "HEDGE", "BUSH", "FLORA", "FLOWER", "LEAF", "LEAVES", "TREE", "FERN", "IVY", "REDWOOD", "PINE", "HILLS"];
/// Metal, paint, plastic and glazed tiles.
const HARD: [&str; 46] = [
    "METAL",
    "STEEL",
    "GALV",
    "RUST",
    "PIPE",
    "TANK",
    "RAILING",
    "GUARDRAIL",
    "GARDRAIL",
    "IRON",
    "CROSSBEAM",
    "GUIRDER",
    "SGN_",
    "SIGN",
    "ADS_",
    "BARREL",
    "HYDRANT",
    "PLASTIC",
    "PLAS",
    "TILES",
    "MARBLE",
    "GLASS",
    "MACHINE",
    "MAILBOX",
    "PHONE",
    "PORTAPOTTY",
    "SATDISH",
    "OBJ_CAR_",
    "OBJ_BUS",
    "TRAILER",
    "TRUCK",
    "BOAT",
    "SHIP",
    "DUMPSTER",
    "TRASHCAN",
    "BIN",
    "CRANE",
    "CHROME",
    "GASPUMP",
    "NEWSPAPERBOX",
    "AIRLINER",
    "CORUGATED",
    "CORREGATE",
    "PROPANE",
    "ORANGEWHITE",
    "GREYB",
];

pub(super) fn of(name: &str) -> RainFinish {
    let name = name.to_ascii_uppercase();
    let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
    if has(&NEVER) {
        return RainFinish::Never;
    }
    if !has(&EARTH) && (has(&PLANT) || name.starts_with("ORG_")) {
        return RainFinish::Plant;
    }
    if has(&HARD) && !name.contains("BRICK") {
        return RainFinish::Hard;
    }
    RainFinish::Porous
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_scenery_gets_the_finish_of_what_it_shows() {
        for (name, finish) in [
            ("TRNS_GRASSA_LD_GRASSA_0", RainFinish::Plant),
            ("TRNS_GRASSA_LC_PAVEMENT", RainFinish::Porous),
            ("ORG_CT_HEDGELP", RainFinish::Plant),
            ("ORG_REDWOOD_TRUNK", RainFinish::Porous),
            ("TRNS_ALL_LF_CLIFFA_01", RainFinish::Porous),
            ("ARC_BARRIERTYPEFWY_JG", RainFinish::Porous),
            ("ARC_BRICKWALLOLDA_RB", RainFinish::Porous),
            ("OBJ_GUARDRAILSA", RainFinish::Hard),
            ("SGN_BACK_001", RainFinish::Hard),
            ("sgn_neon_outline", RainFinish::Never),
            ("SKY_POND_REFLECTION", RainFinish::Never),
        ] {
            assert_eq!(of(name), finish, "{name}");
        }
    }
}

//! Scripted police placements. Challenges use an ordered list of marker keys.
//! The prologue instead names its children `cop_spawn_1`, `cop_spawn_2`.
//! See `docs/specs/ai-pursuit-scripted-spawning.md`.

use blackbox_attrib::{CollectionRef, Database};

use super::{Placement, collection, instances, key_array, name_of, placement, text};

/// The model and ordered marker poses requested by a pursuit challenge.
#[derive(Debug, Clone, PartialEq)]
pub struct ChallengeCops {
    pub model: String,
    pub points: Vec<Placement>,
}

impl ChallengeCops {
    pub(super) fn read(db: &Database, race: CollectionRef<'_>) -> Option<Self> {
        let model = text(race, "CopSpawnType")?;
        let points: Vec<_> = key_array(race, "CopSpawnPoints")
            .into_iter()
            .filter_map(|key| collection(db, key))
            .filter(|marker| marker.get_vector3("Position").is_some())
            .map(placement)
            .filter(|point| point.position.is_finite() && point.heading_deg.is_finite())
            .collect();
        (!points.is_empty()).then_some(Self { model, points })
    }
}

/// The leaf name prefix of a spawn point.
const PREFIX: &str = "cop_spawn_";

/// One cop spawn point.
#[derive(Debug, Clone, PartialEq)]
pub struct CopSpawn {
    /// The collection's key (the hash of its full name).
    pub key: u32,
    /// The full name, for example `16_2_1_d_day_intro/cop_spawn_1`.
    pub name: String,
    /// `Position` in physics space and `Rotation` in degrees.
    pub placement: Placement,
}

impl CopSpawn {
    /// Whether this is a spawn point of the race `race` (a full collection name): its name is the race's, a slash and
    /// `cop_spawn_` with a number.
    pub fn is_of(&self, race: &str) -> bool {
        let Some(leaf) = self.name.strip_prefix(race).and_then(|rest| rest.strip_prefix('/')) else { return false };
        leaf.strip_prefix(PREFIX).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    }
}

/// Every cop spawn point of the database, sorted by name (so `cop_spawn_1` comes before `cop_spawn_2`).
pub(crate) fn cop_spawns(db: &Database) -> Vec<CopSpawn> {
    let mut out: Vec<CopSpawn> = instances(db)
        .filter_map(|c| {
            let name = name_of(c);
            let leaf = name.rsplit('/').next()?;
            leaf.starts_with(PREFIX).then(|| CopSpawn { key: c.key(), name: name.clone(), placement: placement(c) })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    #[ignore = "requires installed gameplay and attribute data"]
    fn installed_challenge_cop_markers() {
        use crate::gameplay::{final_race::FINAL_RACE, load};
        use game_install::GameDir;

        let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("NFSMW_GAME_DIR")).unwrap();
        let data = load(&dir).unwrap();
        let race = data.race_named(FINAL_RACE).unwrap();
        let cops = race.params.challenge_cops.as_ref().unwrap();
        let markers = &data.final_race.as_ref().unwrap().tagged_car_markers;
        assert_eq!(cops.model, "copsportghost");
        assert_eq!(cops.points.len(), 6);
        assert!(cops.points.iter().copied().eq(markers.iter().map(|m| m.placement)));
        let others = data.races.iter().filter(|r| r.name.starts_with("race_bin_challenge/"));
        let openings: Vec<_> = others.filter_map(|r| r.params.challenge_cops.as_ref()).collect();
        assert_eq!(openings.len(), 35);
        assert!(openings.iter().any(|o| o.model != cops.model && o.points.len() != cops.points.len()));
    }

    fn spawn(name: &str) -> CopSpawn {
        CopSpawn { key: 1, name: name.into(), placement: Placement { position: Vec3::ZERO, heading_deg: 0.0 } }
    }

    #[test]
    fn a_spawn_belongs_to_the_race_it_is_a_child_of() {
        let one = spawn("16_2_1_d_day_intro/cop_spawn_1");
        assert!(one.is_of("16_2_1_d_day_intro"));
        assert!(!one.is_of("16_2_2_sprint"));
        assert!(!spawn("16_2_1_d_day_intro/cop_spawn_trigger").is_of("16_2_1_d_day_intro"), "the trigger is no spawn");
        assert!(!spawn("16_2_1_d_day_intro/x/cop_spawn_1").is_of("16_2_1_d_day_intro"), "only direct children");
    }
}

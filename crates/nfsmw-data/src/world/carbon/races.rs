//! The races of Carbon's city that can be driven here (`docs/specs/carbon-races.md`): their grids, gates, laps and walls,
//! from the player's own Carbon files and moved with the city. Who races, the prizes and everything of Carbon's career
//! stay out.

use std::sync::Arc;

use anyhow::{Context, Result};
use blackbox_attrib::{CollectionRef, Database, Value, vlt_hash};
use game_install::GameDir;
use glam::Vec3;

use super::part::Part;
use super::{breakers, place, walls};
use crate::gameplay::{self, BoxTrigger, EngageMarker, GameplayData, Placement, Race, RaceParams, RaceStory, RaceType};

/// The `Region` of the races of Carbon's city.
pub const REGION: &str = "palmont";

const ATTRIBUTES: &str = "GLOBAL/ATTRIBUTES.BIN";
const GAMEPLAY: &str = "GLOBAL/GAMEPLAY.BIN";
/// Carbon's collections of the races, and what they are called here. The shortest road between the gates of each crosses
/// none of its own walls, which is what the opponents follow.
const RACES: [(&str, &str); 3] =
    [("race_bin_muscle/2_1_1", "2_1_1"), ("race_bin_tuner/3_3_1", "3_3_1"), ("race_bin_exotic/4_2_2", "4_2_2")];

/// How close to its start a race is entered on the street, metres.
const ENTRY_RADIUS: f32 = 10.0;

/// The races and the gates they name, in this world's keys, names and places.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CityRaces {
    pub races: Vec<Race>,
    pub triggers: Vec<BoxTrigger>,
    /// Where each race is entered on the street: its start.
    pub engages: Vec<EngageMarker>,
}

impl CityRaces {
    /// The races of a Carbon install, read once per session. A race that does not read is logged and stays out.
    pub fn cached(dir: &GameDir) -> Result<Arc<Self>> {
        crate::memo(dir, &[ATTRIBUTES, GAMEPLAY], || Self::load(dir))
    }

    fn load(dir: &GameDir) -> Result<Self> {
        let mut db = Database::open(&dir.read(ATTRIBUTES).with_context(|| format!("reading {ATTRIBUTES}"))?)
            .with_context(|| format!("reading the collections in {ATTRIBUTES}"))?;
        db.load(&crate::read_unwrapped(dir, GAMEPLAY)?).with_context(|| format!("reading the races in {GAMEPLAY}"))?;
        let mut all = Self::default();
        for (own, id) in RACES {
            if let Err(e) = all.add(&db, own, id) {
                log::warn!("Carbon: the race {id} stays out: {e:#}");
            }
        }
        Ok(all)
    }

    /// `data` with these races after its own, whose order and keys do not change.
    pub fn join(&self, data: &GameplayData) -> GameplayData {
        let mut joined = data.clone();
        joined.races.extend(self.races.iter().cloned());
        joined.triggers.extend(self.triggers.iter().cloned());
        joined.engages.extend(self.engages.iter().cloned());
        joined
    }

    fn add(&mut self, db: &Database, own: &str, id: &str) -> Result<()> {
        let c = gameplay::collection(db, vlt_hash(own)).context("Carbon has no such race")?;
        let name = format!("{REGION}/{id}");
        let icon = gameplay::text(c, "EventIconType").unwrap_or_default();
        let race_type = RaceType::from_icon(&icon).with_context(|| format!("its kind is {icon:?}"))?;
        let start = linked(db, c, "racestart").map(gameplay::placement).context("it has no start")?;
        let finish = linked(db, c, "racefinish").context("it has no finish")?;
        let gates = gameplay::key_array(c, "Checkpoint");
        let gates: Vec<_> = gates.into_iter().filter_map(|key| gameplay::collection(db, key)).collect();
        let mut triggers = vec![gate(finish, format!("{name}/finish"))];
        triggers.extend(gates.iter().enumerate().map(|(i, c)| gate(*c, format!("{name}/checkpoint{}", i + 1))));
        let start = Placement { position: moved(start.position), ..start };
        let key = breakers::own(c.key());
        self.engages.push(EngageMarker { target: key, position: start.position, radius: ENTRY_RADIUS });
        self.races.push(Race {
            key,
            event: Some(name.replace(['/', '_'], ".")),
            event_icon: icon,
            race_type: Some(race_type),
            region: Some(REGION.to_owned()),
            laps: c.get_i32("NumLaps").unwrap_or(1).max(1),
            start: Some(start),
            finish: Some(triggers[0].key),
            checkpoints: triggers[1..].iter().map(|t| t.key).collect(),
            barriers: c.get("Barriers").map(barriers).unwrap_or_default(),
            params: RaceParams {
                looping: race_type == RaceType::Circuit,
                traffic_level: c.get_i32("TrafficLevel").unwrap_or(0),
                route_length: c.get_f32("RaceLength").unwrap_or(0.0),
                initially_unlocked: true,
                ..RaceParams::default()
            },
            story: RaceStory::default(),
            name,
        });
        self.triggers.extend(triggers);
        Ok(())
    }
}

fn linked<'a>(db: &'a Database, c: CollectionRef<'_>, field: &str) -> Option<CollectionRef<'a>> {
    gameplay::collection(db, gameplay::key_field(c, field)?)
}

fn gate(c: CollectionRef<'_>, name: String) -> BoxTrigger {
    let own = gameplay::trigger(c);
    BoxTrigger { key: breakers::own(own.key), name, position: moved(own.position), ..own }
}

fn moved(position: Vec3) -> Vec3 {
    position + Vec3::from_array(place::to_physics(Part::City.offset()))
}

/// The walls of a race: signed 16-bit numbers, `n` for the wall `BARRIER_SPLINE_<n>` and `-n` for it turned.
fn barriers(value: &Value) -> Vec<String> {
    let items = match value {
        Value::Array(items) => items.as_slice(),
        one => std::slice::from_ref(one),
    };
    items.iter().filter_map(barrier).collect()
}

fn barrier(value: &Value) -> Option<String> {
    let number = match value {
        Value::Int16(n) => *n,
        Value::Raw { bytes, .. } => i16::from_le_bytes(bytes.as_slice().try_into().ok()?),
        _ => return None,
    };
    let name = walls::name(u32::from(number.unsigned_abs()));
    match number {
        0 => None,
        ..0 => Some(format!("*{name}")),
        _ => Some(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walls_sign_says_whether_it_is_turned() {
        let raw = Value::Raw { type_key: 1, bytes: (-503i16).to_le_bytes().to_vec() };
        let list = Value::Array(vec![Value::Int16(12), raw, Value::Int16(0), Value::Bool(true)]);
        assert_eq!(barriers(&list), ["BARRIER_SPLINE_PALMONT_12", "*BARRIER_SPLINE_PALMONT_503"]);
    }

    #[test]
    fn places_move_with_the_city() {
        // West in map space is the third axis of physics space.
        assert_eq!(moved(Vec3::new(1.0, 2.0, 3.0)), Vec3::new(1.0, 2.0, -9497.0));
    }

    #[test]
    fn the_races_come_after_the_games_own() {
        let race = |name: &str| Race {
            key: 1,
            name: name.to_owned(),
            event_icon: String::new(),
            race_type: None,
            event: None,
            region: None,
            laps: 1,
            start: None,
            finish: None,
            checkpoints: Vec::new(),
            barriers: Vec::new(),
            params: RaceParams::default(),
            story: RaceStory::default(),
        };
        let data = GameplayData { races: vec![race("a")], ..GameplayData::default() };
        let city = CityRaces { races: vec![race("palmont/b")], ..CityRaces::default() };
        let names: Vec<_> = city.join(&data).races.into_iter().map(|r| r.name).collect();
        assert_eq!(names, ["a", "palmont/b"]);
    }
}

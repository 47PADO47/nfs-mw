//! The order the player gives the mods: `[mods_priority]` in the config file, a number per mod id that takes the place of the priority
//! in the mod's own `mod.toml`. Where two mods change the same thing the higher number wins.
//!
//! ```toml
//! [mods_priority]
//! "example.cars" = 12
//! ```
//!
//! The table is optional. An id no mod has does nothing, and a value that is not a whole number is reported and left out: a wrong line
//! never keeps the game from starting.

use std::collections::BTreeMap;
use std::path::Path;

use blackbox_modding::host::Candidate;
use toml::{Table, Value};

use super::menu_store::write_file;

/// The table's name.
pub const TABLE: &str = "mods_priority";

/// The player's numbers, by mod id.
pub type Priorities = BTreeMap<String, i32>;

/// The numbers in a parsed config file.
pub fn read(config: &Table) -> Priorities {
    let Some(value) = config.get(TABLE) else { return Priorities::new() };
    let Some(table) = value.as_table() else {
        log::warn!("{TABLE} in the config file is not a table; the mods keep their own order");
        return Priorities::new();
    };
    let number = |(id, value): (&String, &Value)| {
        let number = value.as_integer().and_then(|number| i32::try_from(number).ok());
        if number.is_none() {
            log::warn!("{TABLE}: the number of {id:?} is left out: it is not a whole number");
        }
        Some((id.clone(), number?))
    };
    table.iter().filter_map(number).collect()
}

/// Put the player's numbers in the place of the mods' own.
pub fn apply(candidates: &mut [Candidate], priorities: &Priorities) {
    for candidate in candidates {
        if let Some(priority) = priorities.get(&candidate.manifest.id) {
            candidate.manifest.priority = *priority;
        }
    }
}

/// The ids in `loaded` in the order their content is merged, the one that wins last. It is the load order until the player gives an
/// order; from then on the priorities come first and the load order breaks ties, as it does for the files of the mods.
pub fn merge_order(loaded: &[String], candidates: &[Candidate], priorities: &Priorities) -> Vec<String> {
    let mut ordered = loaded.to_vec();
    if priorities.is_empty() {
        return ordered;
    }
    let of = |id: &String| candidates.iter().find(|candidate| candidate.manifest.id == *id);
    ordered.sort_by_key(|id| of(id).map_or(0, |candidate| candidate.manifest.priority));
    ordered
}

/// Save the player's numbers in the config file at `path`. The other keys stay; without numbers the table goes.
pub fn save(path: &Path, priorities: &Priorities) -> Result<(), String> {
    let existing = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(format!("reading {}: {error}", path.display())),
    };
    let mut config: Table = existing.parse().map_err(|error| format!("the config file is not valid TOML: {error}"))?;
    config.remove(TABLE);
    if !priorities.is_empty() {
        let table = priorities.iter().map(|(id, number)| (id.clone(), Value::Integer(i64::from(*number)))).collect();
        config.insert(TABLE.to_owned(), Value::Table(table));
    }
    write_file(path, &toml::to_string(&config).map_err(|error| error.to_string())?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: &str, priority: i32) -> Candidate {
        let text = format!(
            "[mod]\nid = \"{id}\"\nname = \"{id}\"\nversion = \"1.0.0\"\n[api]\nblackbox_modding = \"0.1\"\n\
             [games]\nsupported = [\"*\"]\n[content]\npriority = {priority}\n"
        );
        let manifest = blackbox_modding::host::parse(&text).unwrap();
        Candidate { manifest, dir: id.into(), library: None }
    }

    #[test]
    fn wrong_lines_and_unknown_mods_do_no_harm() {
        let text = "[mods_priority]\n\"a.mod\" = 5\n\"b.mod\" = \"high\"\n\"c.mod\" = 99999999999\n\"not.there\" = 1\n";
        let priorities = read(&text.parse().unwrap());
        assert_eq!(priorities, Priorities::from([("a.mod".into(), 5), ("not.there".into(), 1)]));
        assert!(read(&"mods_priority = 3".parse().unwrap()).is_empty());
        let mut candidates = [candidate("a.mod", 0), candidate("b.mod", 2)];
        apply(&mut candidates, &priorities);
        assert_eq!(candidates.each_ref().map(|candidate| candidate.manifest.priority), [5, 2]);
    }

    #[test]
    fn the_load_order_stands_until_the_player_gives_one() {
        let loaded = ["a", "b", "c"].map(str::to_owned);
        let mut candidates = [candidate("a", 9), candidate("b", 0), candidate("c", 0)];
        assert_eq!(merge_order(&loaded, &candidates, &Priorities::new()), loaded);
        let priorities = Priorities::from([("b".into(), 1)]);
        apply(&mut candidates, &priorities);
        assert_eq!(merge_order(&loaded, &candidates, &priorities), ["c", "b", "a"]);
    }

    #[test]
    fn saving_keeps_the_other_keys_and_an_empty_order_takes_the_table_away() {
        let folder = std::env::temp_dir().join(format!("nfsmw-priority-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("config.toml");
        std::fs::write(&path, "mods = \"all\"\n[carbon]\nenabled = true\n").unwrap();
        let priorities = Priorities::from([("a.mod".into(), -3)]);
        save(&path, &priorities).unwrap();
        let config: Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        assert_eq!(read(&config), priorities);
        assert_eq!((config["mods"].as_str(), config["carbon"]["enabled"].as_bool()), (Some("all"), Some(true)));
        save(&path, &Priorities::new()).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains(TABLE));
        std::fs::remove_dir_all(folder).unwrap();
    }
}

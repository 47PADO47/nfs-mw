//! The Most Wanted 2012 mode: one switch for the look and the sound that the native mods `nfsmw-2012-content` and
//! `fairhaven` read from the player's own install of the 2012 game.
//!
//! The mode is nothing but the game's own choices: the gameplay options those mods add a value to (`[mod_values.nfsmw]`) and
//! the free roam world. The content mod also gets the highest priority, or the trees, roads and signs of other mods would hide
//! its own. What they were before is kept in `launcher.toml`, and comes back when the mode is switched off.

use anyhow::{Context, Result};
use nfsmw_config::modding::priority;
use toml::{Table, Value};

use crate::config;
use crate::paths::Paths;
use crate::switches::{is_on as mod_is_on, switch};

/// The 2012 game, as the other games are known (`other_games::KNOWN`).
pub const GAME: &str = "nfsmw2012";
pub const CONTENT: &str = "nfsmw-2012-content";
/// The mod of the 2012 city, and the id of its world.
pub const CITY: &str = "fairhaven";

/// What the options were before the mode, in `launcher.toml`.
const BEFORE: &str = "mw2012_before";
const OPTIONS: &str = "options";
const WORLD: &str = "world";
const MODS: &str = "mods";
/// The number the mode gave its mod, and the player's own from before, if any.
const RAISED: &str = "raised";
const PRIORITY: &str = "priority";

/// The options with a 2012 value (`mods/nfsmw-2012-content/README.md`), without `option_` and `_variant`. The game reads a
/// value that no mod offers as its own, so one too many does no harm.
const VARIANTS: [&str; 16] = [
    "nitrous",
    "tire_smoke",
    "collision_spark",
    "xenon_spark",
    "wind",
    "grading",
    "sky",
    "trees",
    "bushes",
    "skid_marks",
    "rain_splash",
    "rain_drops",
    "wet_road",
    "road_textures",
    "road_signs",
    "traffic_lights",
];

fn options() -> impl Iterator<Item = (String, &'static str)> {
    let variants = VARIANTS.iter().map(|kind| (format!("option_{kind}_variant"), "mw2012"));
    variants.chain([("option_soundtrack_2012".to_owned(), "on")])
}

fn values(config: &Table) -> Option<&Table> {
    config.get("mod_values")?.get("nfsmw")?.as_table()
}

fn values_mut(config: &mut Table) -> Result<&mut Table> {
    let all = config.entry("mod_values").or_insert_with(|| Value::Table(Table::new()));
    let all = all.as_table_mut().context("mod_values is not a table")?;
    let own = all.entry("nfsmw").or_insert_with(|| Value::Table(Table::new()));
    own.as_table_mut().context("mod_values.nfsmw is not a table")
}

/// Whether the launcher switched the mode on and something of it is still chosen.
pub fn is_on(launcher: &Table, config: &Table) -> bool {
    launcher.get(BEFORE).is_some_and(Value::is_table)
        && values(config)
            .is_some_and(|own| options().any(|(key, value)| own.get(&key).and_then(Value::as_str) == Some(value)))
}

/// Whether free roam starts in the 2012 city.
pub fn in_city(config: &Table) -> bool {
    config::text(config, WORLD) == Some(CITY)
}

/// `highest` is the highest priority of the other mods.
pub fn turn_on(paths: &Paths, city: bool, highest: i32) -> Result<()> {
    let mut table = config::read(&paths.config)?;
    let mut before = apply(&mut table, city)?;
    raise(&mut table, &mut before, highest)?;
    // First what brings it back, then the change.
    config::set(&paths.launcher, BEFORE, Some(Value::Table(before)))?;
    config::edit(&paths.config, |saved| *saved = table)
}

pub fn turn_off(paths: &Paths) -> Result<()> {
    let before = before(paths)?;
    let mut table = config::read(&paths.config)?;
    restore(&mut table, &before)?;
    config::edit(&paths.config, |saved| *saved = table)?;
    config::set(&paths.launcher, BEFORE, None)
}

/// Free roam in the 2012 city or in the one from before, while the mode is on.
pub fn set_city(paths: &Paths, on: bool) -> Result<()> {
    let mut before = before(paths)?;
    let mut table = config::read(&paths.config)?;
    match on {
        true => {
            enter(&mut table, &mut before)?;
            config::set(&paths.launcher, BEFORE, Some(Value::Table(before)))?;
        }
        false => leave(&mut table, &before),
    }
    config::edit(&paths.config, |saved| *saved = table)
}

fn before(paths: &Paths) -> Result<Table> {
    Ok(config::read(&paths.launcher)?.get(BEFORE).and_then(Value::as_table).cloned().unwrap_or_default())
}

/// Choose the 2012 values. Gives what was there.
fn apply(config: &mut Table, city: bool) -> Result<Table> {
    let mut before = Table::new();
    if let Some(world) = config.get(WORLD) {
        before.insert(WORLD.into(), world.clone());
    }
    let own = values_mut(config)?;
    let mut old = Table::new();
    for (key, value) in options() {
        if let Some(was) = own.insert(key.clone(), Value::String(value.into())) {
            old.insert(key, was);
        }
    }
    before.insert(OPTIONS.into(), Value::Table(old));
    enable(config, &mut before, CONTENT)?;
    if city {
        enter(config, &mut before)?;
    }
    Ok(before)
}

fn restore(config: &mut Table, before: &Table) -> Result<()> {
    let own = values_mut(config)?;
    let old = before.get(OPTIONS).and_then(Value::as_table);
    for (key, _) in options() {
        match old.and_then(|old| old.get(&key)) {
            Some(was) => own.insert(key, was.clone()),
            None => own.remove(&key),
        };
    }
    drop_empty(config);
    lower(config, before);
    // A world the player chose since is theirs.
    if in_city(config) {
        put_world(config, before.get(WORLD));
    }
    for id in before.get(MODS).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
        switch(config, id, false)?;
    }
    Ok(())
}

fn raise(config: &mut Table, before: &mut Table, highest: i32) -> Result<()> {
    let own = priority::read(config).get(CONTENT).copied();
    let number = Value::Integer(i64::from(highest.saturating_add(1)));
    let all = config.entry(priority::TABLE).or_insert_with(|| Value::Table(Table::new()));
    all.as_table_mut().context("mods_priority is not a table")?.insert(CONTENT.into(), number.clone());
    before.insert(RAISED.into(), number);
    if let Some(own) = own {
        before.insert(PRIORITY.into(), Value::Integer(own.into()));
    }
    Ok(())
}

/// A number the player gave since is theirs.
fn lower(config: &mut Table, before: &Table) {
    let Some(all) = config.get_mut(priority::TABLE).and_then(Value::as_table_mut) else { return };
    if before.get(RAISED).is_none() || all.get(CONTENT) != before.get(RAISED) {
        return;
    }
    match before.get(PRIORITY) {
        Some(own) => all.insert(CONTENT.into(), own.clone()),
        None => all.remove(CONTENT),
    };
    if all.is_empty() {
        config.remove(priority::TABLE);
    }
}

/// The tables that are there for nothing but the options of the mode.
fn drop_empty(config: &mut Table) {
    let empty = |table: &Table, key: &str| table.get(key).and_then(Value::as_table).is_some_and(Table::is_empty);
    if let Some(all) = config.get_mut("mod_values").and_then(Value::as_table_mut)
        && empty(all, "nfsmw")
    {
        all.remove("nfsmw");
    }
    if empty(config, "mod_values") {
        config.remove("mod_values");
    }
}

fn enter(config: &mut Table, before: &mut Table) -> Result<()> {
    enable(config, before, CITY)?;
    config.insert(WORLD.into(), Value::String(CITY.into()));
    Ok(())
}

fn leave(config: &mut Table, before: &Table) {
    put_world(config, before.get(WORLD).filter(|world| world.as_str() != Some(CITY)));
}

fn put_world(config: &mut Table, world: Option<&Value>) {
    match world {
        Some(world) => config.insert(WORLD.into(), world.clone()),
        None => config.remove(WORLD),
    };
}

/// Switch a mod on, and remember it if it was off.
fn enable(config: &mut Table, before: &mut Table, id: &str) -> Result<()> {
    if mod_is_on(config, id)? {
        return Ok(());
    }
    switch(config, id, true)?;
    let list = before.entry(MODS).or_insert_with(|| Value::Array(Vec::new()));
    list.as_array_mut().context("mw2012_before.mods is not a list")?.push(Value::String(id.into()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = r#"
game_dir = "game"
mods_disabled = ["rockport.traffic", "fairhaven"]
world = "okayama"

[mod_values.nfsmw]
option_sky_variant = "carbon"
ui_style_mod = "example"

[mod_values.other]
fast = true
"#;

    fn config() -> Table {
        CONFIG.parse().unwrap()
    }

    fn folder(config: &str) -> (tempfile::TempDir, Paths) {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        let paths = Paths {
            config: at("config.toml"),
            launcher: at("launcher.toml"),
            logs: at("logs"),
            game: at("game.exe"),
            build: at("build"),
        };
        std::fs::write(&paths.config, config).unwrap();
        std::fs::write(&paths.launcher, "check_updates = true\n").unwrap();
        (dir, paths)
    }

    #[test]
    fn the_mode_goes_on_and_leaves_no_trace_when_it_goes_off() {
        let (_dir, paths) = folder(CONFIG);
        turn_on(&paths, true, 900).unwrap();
        let on = config::read(&paths.config).unwrap();
        assert_eq!(priority::read(&on)[CONTENT], 901, "its trees and roads win over those of other mods");
        assert!(is_on(&config::read(&paths.launcher).unwrap(), &on) && in_city(&on));
        let own = values(&on).unwrap();
        for (key, value) in options() {
            assert_eq!(own[&key].as_str(), Some(value), "{key}");
        }
        assert_eq!(on["mods_disabled"].as_array().unwrap().len(), 1, "the city's mod is on, the other stays off");
        assert_eq!(own["ui_style_mod"].as_str(), Some("example"));

        turn_off(&paths).unwrap();
        assert_eq!(config::read(&paths.config).unwrap(), config());
        let launcher = config::read(&paths.launcher).unwrap();
        assert_eq!(launcher, "check_updates = true".parse().unwrap());
    }

    #[test]
    fn an_empty_profile_goes_back_to_the_games_own_choices() {
        let (_dir, paths) = folder("");
        turn_on(&paths, false, 0).unwrap();
        assert!(!in_city(&config::read(&paths.config).unwrap()));
        turn_off(&paths).unwrap();
        assert_eq!(config::read(&paths.config).unwrap(), Table::new());
    }

    #[test]
    fn the_city_is_a_choice_of_its_own() {
        let (_dir, paths) = folder(CONFIG);
        let world = || config::text(&config::read(&paths.config).unwrap(), WORLD).map(str::to_owned);
        turn_on(&paths, false, 0).unwrap();
        assert_eq!(world().as_deref(), Some("okayama"));
        set_city(&paths, true).unwrap();
        assert_eq!(world().as_deref(), Some(CITY));
        set_city(&paths, false).unwrap();
        assert_eq!(world().as_deref(), Some("okayama"));
        set_city(&paths, true).unwrap();
        turn_off(&paths).unwrap();
        assert_eq!(config::read(&paths.config).unwrap(), config());
    }

    #[test]
    fn a_world_chosen_since_stays() {
        let mut table = config();
        let before = apply(&mut table, true).unwrap();
        table.insert(WORLD.into(), Value::String("nurburgring".into()));
        restore(&mut table, &before).unwrap();
        assert_eq!(config::text(&table, WORLD), Some("nurburgring"));
    }

    #[test]
    fn the_players_own_priority_comes_back_and_a_later_one_stays() {
        let text = format!("[mods_priority]\n\"{CONTENT}\" = 7\n\"rockport.roads\" = 950\n");
        let (_dir, paths) = folder(&text);
        let number = || priority::read(&config::read(&paths.config).unwrap())[CONTENT];
        turn_on(&paths, false, 950).unwrap();
        assert_eq!(number(), 951);
        turn_off(&paths).unwrap();
        assert_eq!(config::read(&paths.config).unwrap(), text.parse().unwrap());

        turn_on(&paths, false, 950).unwrap();
        priority::save(&paths.config, &[(CONTENT.to_owned(), 12)].into()).unwrap();
        turn_off(&paths).unwrap();
        assert_eq!(number(), 12);
    }

    #[test]
    fn values_picked_by_hand_are_not_the_launchers_mode() {
        let by_hand: Table = "[mod_values.nfsmw]\noption_sky_variant = \"mw2012\"".parse().unwrap();
        assert!(!is_on(&Table::new(), &by_hand));
        let launcher: Table = "[mw2012_before]".parse().unwrap();
        assert!(is_on(&launcher, &by_hand) && !is_on(&launcher, &Table::new()));
    }
}

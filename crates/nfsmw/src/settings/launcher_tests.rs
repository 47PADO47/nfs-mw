//! The launcher writes the same config file (`nfsmw-config`): what it writes reads back here, and what it keeps there survives a save.

use nfsmw_config::settings::setting::Setting;
use nfsmw_config::settings::shared::flat;
use nfsmw_config::settings::{advanced, basics, look};
use toml::Table;

use super::{Partial, Percent, Settings, file, mods, write};

/// A settings file from before the standard look that says nothing of its own.
pub(super) const OLD: &str = "graphics_preset = \"custom\"\n";

pub(super) fn all() -> impl Iterator<Item = &'static Setting> {
    basics::SETTINGS.iter().chain(advanced::settings())
}

/// The settings a file gives, as the game loads them.
pub(super) fn load(table: &Table) -> Settings {
    let look = if look::has_look(table) { super::look::layer() } else { Partial::default() };
    super::look::resolve(file::parse(&toml::to_string(table).unwrap(), "test"), look)
}

/// Every graphics setting, with a dot between a table and what is in it.
pub(super) fn listed(settings: &Settings) -> Table {
    flat(&write::merge("", &settings.graphics_layer()).unwrap().parse().unwrap())
}

fn changed(before: &Table, after: &Table) -> Vec<String> {
    let (a, b) = (listed(&load(before)), listed(&load(after)));
    a.keys().chain(b.keys()).filter(|key| a.get(*key) != b.get(*key)).cloned().collect()
}

#[test]
fn the_game_reads_every_value_the_launcher_offers() {
    for setting in all() {
        for choice in setting.choices {
            let mut table: Table = OLD.parse().unwrap();
            setting.put(&mut table, choice);
            assert_eq!(setting.read(&table).as_deref(), Some(choice.value));
            table.remove("graphics_preset");
            let read = file::parse(&toml::to_string(&table).unwrap(), "test");
            assert_ne!(read, Partial::default(), "{} = {} is not read", setting.key, choice.value);
            let saved: Table = write::merge("", &read).unwrap().parse().unwrap();
            assert_eq!(setting.chosen(&saved), setting.chosen(&table), "{} = {}", setting.key, choice.value);
        }
    }
}

/// Someone who opens the launcher first and changes a setting there still gets the standard look, with only that changed.
#[test]
fn a_first_change_in_the_launcher_keeps_the_look_of_a_new_profile() {
    for text in ["", "game_dir = \"C:/game\"\n[installs]\nnfsc = \"C:/other\"\n"] {
        let new: Table = text.parse().unwrap();
        assert_eq!(load(&new), super::look::standard());
        for setting in all() {
            for choice in setting.choices {
                let mut table = new.clone();
                setting.put(&mut table, choice);
                assert!(table.contains_key(look::MARK));
                let other: Vec<_> = changed(&new, &table).into_iter().filter(|key| key != setting.key).collect();
                assert!(other.is_empty(), "{} = {} also changes {other:?}", setting.key, choice.value);
            }
        }
    }
}

#[test]
fn a_profile_from_before_the_look_only_gets_the_change() {
    let old: Table = "game_dir = \"C:/game\"\nmaster_volume = 40\n".parse().unwrap();
    for setting in all() {
        for choice in setting.choices {
            let mut table = old.clone();
            setting.put(&mut table, choice);
            let (before, mut after) = (flat(&old), flat(&table));
            assert!(after.remove(setting.key).is_some());
            assert_eq!(before, after, "{}", setting.key);
            let other: Vec<_> = changed(&old, &table).into_iter().filter(|key| key != setting.key).collect();
            assert!(other.is_empty(), "{} = {} also changes {other:?}", setting.key, choice.value);
        }
    }
}

/// Builds from before the order of the mods write the file with these same functions.
#[test]
fn saving_settings_and_switches_keeps_the_order_of_the_mods() {
    let before = "mods = \"all\"\nmods_disabled = []\n\n[mods_priority]\n\"a.mod\" = 7\n\n[carbon]\nenabled = true\n";
    let saved = write::merge(before, &Partial { master_volume: Some(Percent(40)), ..Partial::default() }).unwrap();
    let saved = mods::merge_list(&saved, mods::DISABLED_KEY, &["b.mod".to_owned()]).unwrap();
    let saved = nfsmw_config::modding::menu_store::with_saved(&saved, "a.mod", "on", true.into()).unwrap();
    let table: Table = saved.parse().unwrap();
    assert_eq!(table["mods_priority"]["a.mod"].as_integer(), Some(7));
    assert_eq!(table["master_volume"].as_integer(), Some(40));
}

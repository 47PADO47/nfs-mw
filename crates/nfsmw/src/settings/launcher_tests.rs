//! The launcher writes the same config file (`nfsmw-config`): what it writes reads back here, and what it keeps there survives a save.

use nfsmw_config::settings::PRESET_KEYS;
use nfsmw_config::settings::setting::Setting;
use nfsmw_config::settings::{advanced, basics};
use toml::Table;

use super::{GraphicsPreset, Partial, Percent, Settings, file, mods, write};

fn all() -> impl Iterator<Item = &'static Setting> {
    basics::SETTINGS.iter().chain(advanced::settings())
}

#[test]
fn the_game_reads_every_value_the_launcher_offers() {
    for setting in all() {
        for choice in setting.choices {
            let mut table = Table::new();
            setting.put(&mut table, choice);
            let read = file::parse(&toml::to_string(&table).unwrap(), "test");
            assert_ne!(read, Partial::default(), "{} = {} is not read", setting.key, choice.value);
            let saved: Table = write::merge("", &read).unwrap().parse().unwrap();
            assert_eq!(setting.chosen(&saved), setting.chosen(&table), "{} = {}", setting.key, choice.value);
        }
    }
}

/// The launcher shows the usual choice as the one that is on while the file says nothing.
#[test]
fn the_usual_choice_is_what_the_game_does_by_itself() {
    let silent = Settings::from(Partial::default());
    let differs = |setting: &&Setting| {
        let mut table = Table::new();
        setting.put(&mut table, &setting.choices[setting.usual]);
        Settings::from(file::parse(&toml::to_string(&table).unwrap(), "test")) != silent
    };
    let wrong: Vec<_> = all().filter(differs).map(|setting| setting.key).collect();
    assert!(wrong.is_empty(), "another choice is usual for {wrong:?}");
}

#[test]
fn the_launcher_knows_the_settings_of_a_preset() {
    for preset in GraphicsPreset::ALL.into_iter().filter(|preset| *preset != GraphicsPreset::Custom) {
        let table: Table = write::merge("", &preset.layer()).unwrap().parse().unwrap();
        assert_eq!(table.keys().collect::<Vec<_>>(), PRESET_KEYS.iter().collect::<Vec<_>>());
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

//! Which settings file has the look of a new profile (docs/graphics-menu.md): `standard_look.toml`, a layer under what the player set and
//! over the built-in defaults. A file from before the look keeps the built-in defaults. A file says which of the two it is by [`MARK`].

use std::sync::OnceLock;

use toml::{Table, Value};

/// The look, as a settings file.
pub const TEXT: &str = include_str!("standard_look.toml");
/// The key of a settings file that has the standard look; its value is the look's version.
pub const MARK: &str = "graphics_look";
const VERSION: i64 = 1;

/// Keys that say nothing about whether the game was played with the file: the setup and the mod manager write them first.
const NEUTRAL: [&str; 8] =
    [MARK, "game_dir", "installs", "carbon", "mods", "mods_disabled", "mods_priority", "mod_values"];

pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| TEXT.parse().expect("the standard look is valid TOML"))
}

/// Whether a settings file has the standard look: it says so, or nothing was set in it yet.
pub fn has_look(table: &Table) -> bool {
    table.contains_key(MARK) || table.keys().all(|key| NEUTRAL.contains(&key.as_str()))
}

/// Mark a file that has the look, before its first setting is written. One from before the look stays as it is.
pub fn mark(table: &mut Table) {
    if has_look(table) {
        table.entry(MARK).or_insert(Value::Integer(VERSION));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setup_leaves_a_profile_new_and_a_setting_makes_it_old() {
        for (text, new) in [
            ("", true),
            ("game_dir = \"C:/game\"\nmods = \"all\"\n[installs]\nnfsc = \"C:/other\"", true),
            ("graphics_look = 1\nvsync = false", true),
            ("game_dir = \"C:/game\"\nvsync = false", false),
        ] {
            let mut table: Table = text.parse().unwrap();
            assert_eq!(has_look(&table), new, "{text}");
            mark(&mut table);
            assert_eq!(table.contains_key(MARK), new, "{text}");
        }
    }
}

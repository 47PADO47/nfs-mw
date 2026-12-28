//! Which settings file has the look of a new profile (docs/graphics-menu.md): a layer under what the player set and over the built-in
//! defaults. A file from before the look keeps the built-in defaults, and one that began with an older look keeps that. A file says
//! which it has by [`MARK`].

use std::sync::LazyLock;

use toml::{Table, Value};

/// The first look, as a settings file.
const FIRST: &str = include_str!("standard_look.toml");
/// What a new profile has beyond it.
const NEW: &str = include_str!("new_profile.toml");
/// The key of a settings file that has a look; its value is the look's version.
pub const MARK: &str = "graphics_look";
const VERSION: i64 = 2;

/// Keys that say nothing about whether the game was played with the file: the setup and the mod manager write them first.
const NEUTRAL: [&str; 8] =
    [MARK, "game_dir", "installs", "carbon", "mods", "mods_disabled", "mods_priority", "mod_values"];

fn parse(text: &str) -> Table {
    text.parse().expect("the look is valid TOML")
}

/// Put `from` over `table`, table by table.
fn lay(table: &mut Table, from: Table) {
    for (key, value) in from {
        match (table.get_mut(&key), value) {
            (Some(Value::Table(inside)), Value::Table(value)) => lay(inside, value),
            (_, value) => {
                table.insert(key, value);
            }
        }
    }
}

/// The look of a profile that starts now.
pub fn table() -> &'static Table {
    static TABLE: LazyLock<Table> = LazyLock::new(|| {
        let mut table = first().clone();
        lay(&mut table, parse(NEW));
        table
    });
    &TABLE
}

/// The look profiles started with before.
pub fn first() -> &'static Table {
    static TABLE: LazyLock<Table> = LazyLock::new(|| parse(FIRST));
    &TABLE
}

/// The look of this settings file; `None` for one from before the look.
pub fn of(file: &Table) -> Option<&'static Table> {
    let version = file.get(MARK).and_then(Value::as_integer);
    has_look(file).then(|| {
        if file.contains_key(MARK) && version.is_none_or(|version| version < VERSION) { first() } else { table() }
    })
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
    fn a_profile_keeps_the_look_it_started_with() {
        let look = |text: &str| of(&text.parse().unwrap());
        for new in ["", "game_dir = \"C:/game\"", "graphics_look = 2\nvsync = true", "graphics_look = 3"] {
            assert_eq!(look(new), Some(table()), "{new}");
        }
        assert_eq!(look("graphics_look = 1\nvsync = true"), Some(first()));
        assert_eq!(look("vsync = true"), None);
        assert_ne!(first(), table());
        let lighting = |table: &Table| table["appearance"]["lighting"].as_table().unwrap().len();
        assert_eq!(lighting(first()), lighting(table()), "the new values are laid over the old ones");
        let mut old: Table = "graphics_look = 1".parse().unwrap();
        mark(&mut old);
        assert_eq!(old[MARK].as_integer(), Some(1));
    }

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

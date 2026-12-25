//! Which part of the config file can go to someone else: how the game looks, sounds and drives. What is about this PC or its owner
//! stays: folders, mods, the screen it plays on, and everything for playing together.

use toml::{Table, Value};

/// Keys that stay, whatever is in them.
const PRIVATE: [&str; 8] = ["game_dir", "installs", "carbon", "monitor", "language", "mod", "mods", "net"];
/// So do keys that start like this: which mods may run is never decided by a file from someone else.
const PRIVATE_STARTS: [&str; 5] = ["mod_", "mods_", "net_", "network", "discord"];
/// And keys that end like this.
const PRIVATE_ENDS: [&str; 5] = ["dir", "folder", "path", "file", "name"];

fn is_private_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    PRIVATE.contains(&key.as_str())
        || PRIVATE_STARTS.iter().any(|start| key.starts_with(start))
        || PRIVATE_ENDS.iter().any(|end| key == *end || key.ends_with(&format!("_{end}")))
}

/// A text that may lead somewhere on a disk or a network.
fn is_place(text: &str) -> bool {
    let text = text.trim();
    let drive = text.as_bytes().get(1) == Some(&b':') && text.as_bytes()[0].is_ascii_alphabetic();
    drive || text.contains('\\') || text.contains("//") || text.starts_with(['/', '~', '%', '$'])
}

fn is_private(value: &Value) -> bool {
    match value {
        Value::String(text) => is_place(text),
        Value::Array(values) => values.iter().any(is_private),
        Value::Table(table) => table.iter().any(|(key, value)| is_private_key(key) || is_private(value)),
        _ => false,
    }
}

/// Split the file in what can go to someone else and what stays here.
pub fn split(table: &Table) -> (Table, Table) {
    let (mut shared, mut private) = (Table::new(), Table::new());
    for (key, value) in table {
        if is_private_key(key) {
            private.insert(key.clone(), value.clone());
            continue;
        }
        if let Value::Table(inside) = value {
            let (ours, theirs) = split(inside);
            if !ours.is_empty() || theirs.is_empty() {
                shared.insert(key.clone(), Value::Table(ours));
            }
            if !theirs.is_empty() {
                private.insert(key.clone(), Value::Table(theirs));
            }
            continue;
        }
        let side = if is_private(value) { &mut private } else { &mut shared };
        side.insert(key.clone(), value.clone());
    }
    (shared, private)
}

/// The file `mine` with the shared part of `theirs` in place of its own.
pub fn take_over(mine: &Table, theirs: &Table) -> Table {
    let mut result = split(theirs).0;
    lay_over(&mut result, split(mine).1);
    result
}

fn lay_over(under: &mut Table, over: Table) {
    for (key, value) in over {
        let both = under.get(&key).is_some_and(Value::is_table) && value.is_table();
        if !both {
            under.insert(key, value);
            continue;
        }
        if let (Some(Value::Table(under)), Value::Table(over)) = (under.get_mut(&key), value) {
            lay_over(under, over);
        }
    }
}

/// How many single settings differ between the shared parts of two files.
pub fn differences(a: &Table, b: &Table) -> usize {
    let (a, b) = (flat(&split(a).0), flat(&split(b).0));
    // Which look the file is made for comes along; it is no setting of its own.
    let (a, b) = (without_mark(a), without_mark(b));
    let changed = a.iter().filter(|(key, value)| b.get(key.as_str()) != Some(*value)).count();
    changed + b.keys().filter(|key| !a.contains_key(*key)).count()
}

fn without_mark(mut table: Table) -> Table {
    table.remove(super::look::MARK);
    table
}

/// Every single setting, with a dot between a table and what is in it.
pub fn flat(table: &Table) -> Table {
    let mut result = Table::new();
    for (key, value) in table {
        match value {
            Value::Table(inside) => {
                result.extend(flat(inside).into_iter().map(|(name, value)| (format!("{key}.{name}"), value)));
            }
            value => drop(result.insert(key.clone(), value.clone())),
        }
    }
    result
}

/// The first setting that is another kind of thing in the two files, such as a number that became a table.
pub fn clash(mine: &Table, theirs: &Table) -> Option<String> {
    let kind = |value: &Value| match value {
        Value::Table(_) => 1,
        Value::Array(_) => 2,
        Value::Datetime(_) => 3,
        _ => 0,
    };
    for (key, theirs) in theirs {
        let Some(mine) = mine.get(key) else { continue };
        if kind(mine) != kind(theirs) {
            return Some(key.clone());
        }
        if let (Value::Table(mine), Value::Table(theirs)) = (mine, theirs)
            && let Some(inside) = clash(mine, theirs)
        {
            return Some(format!("{key}.{inside}"));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINE: &str = r#"
        game_dir = 'E:\Games\Mine'
        master_volume = 40
        monitor = "My screen"
        mods_disabled = ["a"]
        odd = "\\\\server\\share"
        [mods_priority]
        "a.mod" = 7
        [custom_music]
        enabled = true
        folder = "music"
        [net]
        player_name = "Me"
        [appearance.lighting]
        sun_shadows = true
        [appearance.display]
        mode = "on"
    "#;

    fn table(text: &str) -> Table {
        text.parse().unwrap()
    }

    #[test]
    fn nothing_about_the_pc_or_its_owner_is_shared() {
        let shared = split(&table(MINE)).0;
        let expected = "master_volume = 40\n[custom_music]\nenabled = true\n[appearance]\nlighting.sun_shadows = true\ndisplay.mode = \"on\"";
        assert_eq!(shared, table(expected));
        for place in [r"C:\x", "c:/x", r"\\pc\share", "/home/me", "~/games", "%APPDATA%", "file://x"] {
            assert!(is_place(place), "{place}");
        }
        for plain in ["100%", "1920x1080", "anisotropic-16x", "ea_trax", "auto", "#ff8800"] {
            assert!(!is_place(plain), "{plain}");
        }
    }

    #[test]
    fn a_file_from_someone_else_changes_only_what_can_be_shared() {
        let theirs = table(
            "master_volume = 90\nmods = \"all\"\ngame_dir = 'D:/x'\n[custom_music]\nenabled = false\nfolder = 'D:/y'\n[mods_priority]\nx = 1",
        );
        let mine = table(MINE);
        let result = take_over(&mine, &theirs);
        assert_eq!(result["master_volume"].as_integer(), Some(90));
        assert_eq!(result["custom_music"]["enabled"].as_bool(), Some(false));
        assert_eq!(result["custom_music"]["folder"].as_str(), Some("music"));
        assert!(!result.contains_key("mods") && !result.contains_key("appearance"));
        assert_eq!(split(&result).1, split(&mine).1);
        assert_eq!(differences(&mine, &theirs), 4);
        assert_eq!(differences(&mine, &mine), 0);
    }

    #[test]
    fn a_setting_of_another_kind_is_found() {
        let theirs = table("[custom_music]\nenabled = [1]");
        assert_eq!(clash(&table(MINE), &theirs).as_deref(), Some("custom_music.enabled"));
        assert_eq!(clash(&table(MINE), &table("master_volume = 0.5\nnew = 1")), None);
    }
}

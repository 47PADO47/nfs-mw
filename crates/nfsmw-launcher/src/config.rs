//! The two files the launcher writes: the game's config file and its own `launcher.toml`. A write reads the file again first, changes
//! only the keys it is about, and puts the new file in place in one step, so a crash or a running game never leaves half a file.

use std::io::ErrorKind;
use std::path::Path;

use anyhow::{Context, Result};
use toml::{Table, Value};

/// The file as a table; empty when there is none.
pub fn read(path: &Path) -> Result<Table> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error).with_context(|| format!("reading {}", path.display())),
    };
    text.parse().with_context(|| format!("{} is not valid TOML", path.display()))
}

/// Change the file: read it, let `change` edit the table, and write it back.
pub fn edit(path: &Path, change: impl FnOnce(&mut Table)) -> Result<()> {
    let mut table = read(path)?;
    change(&mut table);
    let folder = path.parent().context("the file has no folder")?;
    std::fs::create_dir_all(folder).with_context(|| format!("creating {}", folder.display()))?;
    let temporary = path.with_extension("launcher.tmp");
    std::fs::write(&temporary, toml::to_string(&table)?).with_context(|| format!("writing {}", temporary.display()))?;
    std::fs::rename(&temporary, path).with_context(|| format!("saving {}", path.display()))
}

/// Set one key, or take it out (`None`).
pub fn set(path: &Path, key: &str, value: Option<Value>) -> Result<()> {
    edit(path, |table| {
        match value {
            Some(value) => table.insert(key.to_owned(), value),
            None => table.remove(key),
        };
    })
}

pub fn text<'a>(table: &'a Table, key: &str) -> Option<&'a str> {
    table.get(key)?.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_keeps_every_other_key_and_a_broken_file_is_left_alone() {
        let folder = std::env::temp_dir().join(format!("nfsmw-launcher-config-{}", std::process::id()));
        let path = folder.join("deep/config.toml");
        set(&path, "a", Some(Value::Integer(1))).unwrap();
        set(&path, "b", Some(Value::Boolean(true))).unwrap();
        set(&path, "a", None).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "b = true\n");
        std::fs::write(&path, "not = [toml").unwrap();
        assert!(set(&path, "a", None).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not = [toml", "the player's file is not lost");
        std::fs::remove_dir_all(folder).unwrap();
    }
}

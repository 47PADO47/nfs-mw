//! The switches of the mods in the config file, for what flips more than one: a whole category, or a mode.

use anyhow::{Context, Result};
use nfsmw_config::modding::manager::switched;
use nfsmw_config::modding::policy::policy;
use nfsmw_config::settings::mods::{ALLOWLIST_KEY, ModsSettings};
use toml::{Table, Value};

use crate::config;
use crate::library;
use crate::paths::Paths;

/// The mods that were on when their category was switched off, by category, in `launcher.toml`.
const OFF: &str = "mods_category_off";

pub fn is_on(config: &Table, id: &str) -> Result<bool> {
    Ok(policy(&chosen(config)?).allows(id))
}

pub fn switch(config: &mut Table, id: &str, on: bool) -> Result<()> {
    let (key, next) = switched(&chosen(config)?, id, on).context("mods are switched off")?;
    let list = match key {
        ALLOWLIST_KEY => next.allowlist,
        _ => next.disabled,
    };
    config.insert(key.into(), names(list));
    Ok(())
}

fn chosen(config: &Table) -> Result<ModsSettings> {
    Ok(library::choice(&toml::to_string(config)?, config))
}

fn names(list: impl IntoIterator<Item = String>) -> Value {
    Value::Array(list.into_iter().map(Value::String).collect())
}

/// Switch the mods `ids` of a category off, or back on. What was off before the category went off stays off; a category that
/// did not go off this way comes on whole.
pub fn flip_category(paths: &Paths, category: &str, ids: &[&str]) -> Result<()> {
    let mut table = config::read(&paths.config)?;
    let mut on = Vec::new();
    for id in ids {
        if is_on(&table, id)? {
            on.push(*id);
        }
    }
    let off = !on.is_empty();
    let launcher = config::read(&paths.launcher)?;
    let kept = launcher.get(OFF).and_then(|all| all.get(category)).and_then(Value::as_array);
    let kept: Vec<_> =
        ids.iter().copied().filter(|id| kept.is_some_and(|k| k.iter().any(|v| v.as_str() == Some(id)))).collect();
    let flip = match (off, kept.is_empty()) {
        (true, _) => &on[..],
        (false, true) => ids,
        (false, false) => &kept[..],
    };
    for id in flip {
        switch(&mut table, id, !off)?;
    }
    config::edit(&paths.launcher, |table| {
        let mut all = table.get(OFF).and_then(Value::as_table).cloned().unwrap_or_default();
        match off {
            true => all.insert(category.into(), names(on.iter().map(|id| (*id).to_owned()))),
            false => all.remove(category),
        };
        match all.is_empty() {
            true => table.remove(OFF),
            false => table.insert(OFF.into(), Value::Table(all)),
        };
    })?;
    config::edit(&paths.config, |saved| *saved = table)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_category_goes_off_and_comes_back_the_way_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        let paths = Paths {
            config: at("config.toml"),
            launcher: at("launcher.toml"),
            logs: at("logs"),
            game: at("game.exe"),
            build: at("build"),
        };
        std::fs::write(&paths.config, "mods_disabled = [\"b\", \"other\"]\n").unwrap();
        let traffic = ["a", "b", "c"];
        let states = || {
            let config = config::read(&paths.config).unwrap();
            ["a", "b", "c", "other", "police"].map(|id| is_on(&config, id).unwrap())
        };
        assert_eq!(states(), [true, false, true, false, true]);
        flip_category(&paths, "Traffic", &traffic).unwrap();
        assert_eq!(states(), [false, false, false, false, true], "the whole category, and nothing else");
        flip_category(&paths, "Traffic", &traffic).unwrap();
        assert_eq!(states(), [true, false, true, false, true], "b was off before");
        assert!(!config::read(&paths.launcher).unwrap().contains_key(OFF));

        for id in ["a", "c"] {
            config::edit(&paths.config, |table| switch(table, id, false).unwrap()).unwrap();
        }
        flip_category(&paths, "Traffic", &traffic).unwrap();
        assert_eq!(states(), [true, true, true, false, true], "switched off one by one: it comes on whole");
    }
}

//! What a setting is when the file is silent. `known.toml` holds what the game does by itself, what its older presets stand for, and the
//! values of every quality choice. A test of the game writes it from the game's own code and fails when the two differ
//! (docs/launcher.md).

use std::sync::OnceLock;

use toml::{Table, Value};

use super::look;

/// The file with what the game knows.
pub const TEXT: &str = include_str!("known.toml");

fn known() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| TEXT.parse().expect("known.toml is valid TOML"))
}

/// A part of `known.toml`, such as `usual` or `quality.shadows`.
pub(super) fn part(name: &str) -> Option<&'static Table> {
    at(known(), name)?.as_table()
}

/// What `table` itself says at `key`, which has a dot between a table and what is in it.
pub fn at<'a>(table: &'a Table, key: &str) -> Option<&'a Value> {
    let mut parts = key.split('.');
    let first = table.get(parts.next()?)?;
    parts.try_fold(first, |value, part| value.get(part))
}

/// The older preset the file names, as the settings it stands for.
pub(super) fn old_preset(table: &Table) -> Option<&'static Table> {
    let name = table.get("graphics_preset")?.as_str()?.trim().to_ascii_lowercase();
    part("presets")?.get(&name)?.as_table()
}

/// Whether `value` of an older preset gives way to the look: one with a better upscaler keeps it, since those presets name FSR 1 at
/// full size, where it does nothing.
pub(super) fn yields(table: &Table, key: &str, value: &Value) -> bool {
    key == "upscaler" && value.as_str() == Some("fsr1") && look::of(table).is_some_and(|look| look.contains_key(key))
}

/// What the game makes of `key` with this file: the file itself, then an older preset, the standard look, and the built-in default.
pub fn now<'a>(table: &'a Table, key: &str) -> Option<&'a Value> {
    let standard = || {
        // The game takes a table such as `appearance` whole, from the file or from the look.
        let whole = table.contains_key(key.split('.').next()?);
        (!whole).then(|| at(look::of(table)?, key))?
    };
    let preset = || old_preset(table)?.get(key).filter(|value| !yields(table, key, value));
    at(table, key).or_else(preset).or_else(standard).or_else(|| part("usual")?.get(key))
}

/// Set the value at `key`. A new file gets the mark of the standard look first, and with the first value inside a table the rest of what
/// the look has there, since the game would lose it otherwise.
pub fn put(table: &mut Table, key: &str, value: Value) {
    look::mark(table);
    let mut parts: Vec<&str> = key.split('.').collect();
    let last = parts.pop().unwrap_or_default();
    if let Some(first) = parts.first().filter(|first| !table.contains_key(**first))
        && let Some(whole) = look::of(table).and_then(|look| look.get(*first))
    {
        table.insert((*first).to_owned(), whole.clone());
    }
    let inside = parts.into_iter().fold(table, |table, part| {
        let slot = table.entry(part).or_insert_with(|| Value::Table(Table::new()));
        if !slot.is_table() {
            *slot = Value::Table(Table::new());
        }
        slot.as_table_mut().expect("a table was just put there")
    });
    inside.insert(last.to_owned(), value);
}

/// Whether two values are the same to the game, which keeps numbers in single precision.
pub fn same(a: &Value, b: &Value) -> bool {
    let number = |value: &Value| value.as_float().or(value.as_integer().map(|number| number as f64));
    if let (Some(a), Some(b)) = (number(a), number(b)) {
        return a as f32 == b as f32;
    }
    match (a, b) {
        (Value::String(a), Value::String(b)) => a.trim().eq_ignore_ascii_case(b),
        _ => a == b,
    }
}

//! One setting of the game as a tool outside the game shows it: a key of the config file, a few values, and words for the player.

use toml::{Table, Value};

use super::{PRESET_KEYS, advanced, basics};

/// One value of a setting: what the file says and what the player reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub value: &'static str,
    pub label: &'static str,
    /// Other keys that belong with it, with the text they get.
    pub also: &'static [(&'static str, &'static str)],
}

/// Another setting that must have one of these values, or this one does nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Needs {
    pub key: &'static str,
    pub values: &'static [&'static str],
    /// What to tell the player when it has not. Empty: leave the setting out of sight.
    pub told: &'static str,
}

/// One setting with its choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Setting {
    /// Where it is in the file, with a dot between a table and what is in it.
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub choices: &'static [Choice],
    /// The place of the choice the game makes when the file says nothing.
    pub usual: usize,
    /// The file keeps it as true or false.
    pub switch: bool,
    pub needs: Option<Needs>,
}

/// What most settings have in common.
pub const PLAIN: Setting = Setting { key: "", label: "", help: "", choices: &[], usual: 0, switch: false, needs: None };
/// The choices of a setting that is on or off.
pub const ON_OFF: &[Choice] = &[choice("false", "Off"), choice("true", "On")];

pub const fn choice(value: &'static str, label: &'static str) -> Choice {
    Choice { value, label, also: &[] }
}

impl Setting {
    /// The setting with this key, among all that a tool shows.
    pub fn with_key(key: &str) -> Option<&'static Self> {
        basics::SETTINGS.iter().chain(advanced::settings()).find(|setting| setting.key == key)
    }

    fn value<'a>(&self, table: &'a Table) -> Option<&'a Value> {
        let mut parts = self.key.split('.');
        let first = table.get(parts.next()?)?;
        parts.try_fold(first, |value, part| value.get(part))
    }

    /// Whether the file says anything about it, even something that makes no sense.
    pub fn is_there(&self, table: &Table) -> bool {
        self.value(table).is_some()
    }

    /// What the file says now, as text. `None` when it says nothing.
    pub fn read(&self, table: &Table) -> Option<String> {
        match self.value(table)? {
            Value::String(text) => Some(text.trim().to_ascii_lowercase()),
            Value::Boolean(on) => Some(on.to_string()),
            Value::Integer(number) => Some(number.to_string()),
            _ => None,
        }
    }

    /// The file says nothing and a graphics preset decides.
    pub fn follows_preset(&self, table: &Table) -> bool {
        let preset = table.get("graphics_preset").and_then(Value::as_str).unwrap_or("custom");
        PRESET_KEYS.contains(&self.key) && !preset.eq_ignore_ascii_case("custom") && self.read(table).is_none()
    }

    /// The choice that is on, if it is one of these.
    pub fn chosen(&self, table: &Table) -> Option<usize> {
        if self.follows_preset(table) {
            return None;
        }
        let Some(value) = self.read(table) else { return Some(self.usual) };
        self.choices.iter().position(|choice| choice.value == value)
    }

    /// What is missing for this setting to do something.
    pub fn missing(&self, table: &Table) -> Option<Needs> {
        let needs = self.needs?;
        let other = Self::with_key(needs.key)?;
        if other.follows_preset(table) {
            return None;
        }
        let value = other.read(table).unwrap_or_else(|| other.choices[other.usual].value.to_owned());
        (!needs.values.contains(&value.as_str())).then_some(needs)
    }

    /// Put `choice` in the file's table. A graphics preset takes the place of the single settings it stands for, as in the game's menu.
    pub fn put(&self, table: &mut Table, choice: &Choice) {
        let value = match self.switch {
            true => Value::Boolean(choice.value == "true"),
            false => Value::String(choice.value.to_owned()),
        };
        if self.key == "graphics_preset" && choice.value != "custom" {
            PRESET_KEYS.iter().for_each(|key| drop(table.remove(*key)));
        }
        put_at(table, self.key, value);
        choice.also.iter().for_each(|(key, text)| put_at(table, key, Value::String((*text).to_owned())));
    }
}

/// Set the value at `key`, and make the tables it is in where there are none.
fn put_at(table: &mut Table, key: &str, value: Value) {
    let mut parts: Vec<&str> = key.split('.').collect();
    let last = parts.pop().unwrap_or_default();
    let inside = parts.into_iter().fold(table, |table, part| {
        let slot = table.entry(part).or_insert_with(|| Value::Table(Table::new()));
        if !slot.is_table() {
            *slot = Value::Table(Table::new());
        }
        slot.as_table_mut().expect("a table was just put there")
    });
    inside.insert(last.to_owned(), value);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setting(key: &str) -> &'static Setting {
        Setting::with_key(key).unwrap()
    }

    #[test]
    fn a_setting_inside_a_table_keeps_what_is_beside_it() {
        let mut table: Table = "detail = { car = \"low\", highest_player = true }".parse().unwrap();
        let world = setting("detail.world");
        world.put(&mut table, &world.choices[0]);
        assert_eq!(world.chosen(&table), Some(0));
        assert_eq!(setting("detail.car").chosen(&table), Some(0));
        assert_eq!(table["detail"]["highest_player"].as_bool(), Some(true));
        let mut odd: Table = "detail = 3".parse().unwrap();
        world.put(&mut odd, &world.choices[1]);
        assert_eq!(world.chosen(&odd), Some(1));
    }

    #[test]
    fn a_preset_decides_until_the_player_does() {
        let upscaler = setting("upscaler");
        let mut table: Table = "graphics_preset = \"high\"".parse().unwrap();
        assert!(upscaler.follows_preset(&table));
        assert_eq!(upscaler.chosen(&table), None);
        upscaler.put(&mut table, &upscaler.choices[0]);
        assert_eq!(upscaler.chosen(&table), Some(0));
        assert_eq!(upscaler.chosen(&Table::new()), Some(upscaler.usual));
    }

    #[test]
    fn a_setting_says_what_it_needs() {
        let frames = setting("frame_generation");
        assert_eq!(frames.missing(&Table::new()).map(|needs| needs.key), Some("vsync"));
        assert_eq!(frames.missing(&"vsync = false".parse().unwrap()), None);
        for setting in advanced::settings().filter_map(|setting| setting.needs) {
            let other = Setting::with_key(setting.key).unwrap();
            let known = |value: &&str| other.choices.iter().any(|choice| choice.value == *value);
            assert!(setting.values.iter().all(known), "{}", setting.key);
        }
    }
}

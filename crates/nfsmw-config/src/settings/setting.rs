//! One setting of the game as a tool outside the game shows it: a key of the config file, a few values, and words for the player.

use toml::{Table, Value};

use super::known::{at, now, put};
use super::{advanced, basics};

/// One value of a setting: what the file says and what the player reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub value: &'static str,
    pub label: &'static str,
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
    /// The file keeps it as true or false.
    pub switch: bool,
    pub needs: Option<Needs>,
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.trim().to_ascii_lowercase()),
        Value::Boolean(on) => Some(on.to_string()),
        Value::Integer(number) => Some(number.to_string()),
        _ => None,
    }
}

/// What most settings have in common.
pub const PLAIN: Setting = Setting { key: "", label: "", help: "", choices: &[], switch: false, needs: None };
/// The choices of a setting that is on or off.
pub const ON_OFF: &[Choice] = &[choice("false", "Off"), choice("true", "On")];

pub const fn choice(value: &'static str, label: &'static str) -> Choice {
    Choice { value, label }
}

impl Setting {
    /// The setting with this key, among all that a tool shows.
    pub fn with_key(key: &str) -> Option<&'static Self> {
        basics::SETTINGS.iter().chain(advanced::settings()).find(|setting| setting.key == key)
    }

    /// Whether the file says anything about it, even something that makes no sense.
    pub fn is_there(&self, table: &Table) -> bool {
        at(table, self.key).is_some()
    }

    /// What it is in the game now, as text: what the file says, or else what the game does by itself.
    pub fn read(&self, table: &Table) -> Option<String> {
        text(now(table, self.key)?)
    }

    /// The file says something about it that cannot be right.
    pub fn is_odd(&self, table: &Table) -> bool {
        at(table, self.key).is_some_and(|value| text(value).is_none())
    }

    /// The choice that is on, if it is one of these.
    pub fn chosen(&self, table: &Table) -> Option<usize> {
        let value = self.read(table)?;
        self.choices.iter().position(|choice| choice.value == value)
    }

    /// What is missing for this setting to do something.
    pub fn missing(&self, table: &Table) -> Option<Needs> {
        let needs = self.needs?;
        let value = Self::with_key(needs.key)?.read(table)?;
        (!needs.values.contains(&value.as_str())).then_some(needs)
    }

    /// Put `choice` in the file's table.
    pub fn put(&self, table: &mut Table, choice: &Choice) {
        let value = match self.switch {
            true => Value::Boolean(choice.value == "true"),
            false => Value::String(choice.value.to_owned()),
        };
        put(table, self.key, value);
    }
}

#[cfg(test)]
mod tests {
    use super::super::look;
    use super::*;

    fn setting(key: &str) -> &'static Setting {
        Setting::with_key(key).unwrap()
    }

    #[test]
    fn an_old_preset_decides_until_the_player_does() {
        let upscaler = setting("upscaler");
        let mut table: Table = "graphics_preset = \"low\"".parse().unwrap();
        assert_eq!(upscaler.read(&table).as_deref(), Some("bilinear"));
        upscaler.put(&mut table, &upscaler.choices[2]);
        assert_eq!(upscaler.chosen(&table), Some(2));
        for (text, upscales) in [
            ("graphics_look = 2\ngraphics_preset = \"high\"", "auto"),
            ("graphics_look = 1\ngraphics_preset = \"high\"", "fsr1"),
            ("graphics_look = 2\ngraphics_preset = \"low\"", "bilinear"),
        ] {
            assert_eq!(upscaler.read(&text.parse().unwrap()).as_deref(), Some(upscales), "{text}");
        }
    }

    #[test]
    fn a_first_choice_inside_a_table_brings_the_rest_of_the_look_along() {
        let hdr = setting("appearance.display.mode");
        let mut new = Table::new();
        hdr.put(&mut new, &hdr.choices[0]);
        assert_eq!(hdr.chosen(&new), Some(0));
        assert_eq!(at(&new, "appearance.lighting.sun_shadows"), at(look::table(), "appearance.lighting.sun_shadows"));
        assert!(new.contains_key(look::MARK));
        let mut old: Table = "master_volume = 40".parse().unwrap();
        hdr.put(&mut old, &hdr.choices[0]);
        assert_eq!(old, "master_volume = 40\nappearance.display.mode = \"off\"".parse().unwrap());
        let mut odd: Table = "appearance = 3".parse().unwrap();
        hdr.put(&mut odd, &hdr.choices[1]);
        assert_eq!(hdr.chosen(&odd), Some(1));
    }

    #[test]
    fn a_setting_says_what_it_needs() {
        let frames = setting("frame_generation");
        assert_eq!(frames.missing(&"vsync = true".parse().unwrap()).map(|needs| needs.key), Some("vsync"));
        assert_eq!(frames.missing(&Table::new()), None, "a new profile has it off");
        for setting in advanced::settings().filter_map(|setting| setting.needs) {
            let other = Setting::with_key(setting.key).unwrap();
            let known = |value: &&str| other.choices.iter().any(|choice| choice.value == *value);
            assert!(setting.values.iter().all(known), "{}", setting.key);
        }
    }
}

//! The graphics choices of the game's own menu (docs/graphics-menu.md) for a tool outside the game: the preset, the quality choices it is
//! made of, and what is traced with rays. The values come from `known.toml`.

use toml::{Table, Value};

use super::known::{now, old_preset, part, put, same, yields};

/// The presets, from the lightest: the name in the file and the one the player reads.
pub const PRESETS: [(&str, &str); 4] =
    [("low", "Performance"), ("balanced", "Balanced"), ("high", "High"), ("very-high", "Ultra")];
/// The same four for a single choice.
pub const STEPS: [&str; 4] = ["Low", "Medium", "High", "Ultra"];
/// What can be traced with rays.
pub const RAYS: [&str; 5] = ["Off", "Reflections", "Reflections and shadows", "Everything", "Path tracing"];

const RAY_SWITCH: &str = "ray_tracing";
/// How many surfaces the bounced light visits, and the switch without which that means nothing.
const BOUNCES: (&str, &str) = ("appearance.lighting.diffuse_bounces", "appearance.lighting.bounce_light");
/// Other car materials choose these themselves.
const ONLY_GLOSSY: [&str; 4] = ["reflection_content", "reflection_cube_size", "reflection_distance", "reflection_lod"];

/// One quality choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quality {
    /// Its part of `known.toml`.
    pub name: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    /// The key and value that say it is off, when it can be.
    pub off: Option<(&'static str, &'static str)>,
}

/// Where a quality choice stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Off,
    /// One of [`STEPS`].
    At(usize),
    /// Some value in it was tuned by hand.
    Changed,
}

const fn quality(name: &'static str, label: &'static str, help: &'static str) -> Quality {
    Quality { name, label, help, off: None }
}

/// The quality choices the player sees.
pub const QUALITIES: [Quality; 7] = [
    Quality {
        off: Some(("appearance.lighting.sun_shadows", "false")),
        ..quality(
            "shadows",
            "Shadow quality",
            "How sharp the shadows are and how far they reach. Costs the most speed.",
        )
    },
    Quality {
        off: Some(("reflections", "off")),
        ..quality("reflections", "Reflection quality", "The street in the paint of cars and in wet roads.")
    },
    quality("lamps", "Local light quality", "How many lamps and headlights light the street, and cast shadows."),
    quality("surface", "Surface quality", "Relief in walls and roads."),
    Quality {
        off: Some(("ao", "off")),
        ..quality("ambient", "Ambient occlusion", "Soft shade under cars and where walls meet.")
    },
    quality("world", "World quality", "How far away the city keeps its full models."),
    quality("car", "Car quality", "How soon a car far away becomes a simpler one."),
];
/// Set by the presets only.
const EFFECTS: Quality = quality("effects", "", "");

/// Every quality choice, also the one without a row.
pub fn all() -> impl Iterator<Item = &'static Quality> {
    QUALITIES.iter().chain([&EFFECTS])
}

fn is_text(table: &Table, key: &str, text: &str) -> bool {
    match now(table, key) {
        Some(Value::String(value)) => value.trim().eq_ignore_ascii_case(text),
        Some(Value::Boolean(on)) => on.to_string() == text,
        _ => false,
    }
}

/// Whether the game uses the quality choices: not with the Original PC look, which has its own.
pub fn is_used(table: &Table) -> bool {
    !is_text(table, "appearance.style", "original-pc") && !is_text(table, "renderer", "bevy")
}

impl Quality {
    /// Its keys, each with the value of every step.
    fn keys(&self, table: &Table) -> Vec<(&'static str, &'static Vec<Value>)> {
        let glossy = is_text(table, "car_shading", "glossy");
        let keys = part("quality").and_then(|all| all.get(self.name)?.as_table()).into_iter().flatten();
        keys.filter(|(key, _)| glossy || !ONLY_GLOSSY.contains(&key.as_str()))
            .filter_map(|(key, values)| Some((key.as_str(), values.as_array()?)))
            .collect()
    }

    pub fn level(&self, table: &Table) -> Level {
        if self.off.is_some_and(|(key, value)| is_text(table, key, value)) {
            return Level::Off;
        }
        let keys = self.keys(table);
        let is_at = |step: &usize| keys.iter().all(|(key, values)| is_now(table, key, values.get(*step)));
        // Several presets can share a level; the one that was chosen is the one to name.
        preset_named(table).into_iter().chain((0..PRESETS.len()).rev()).find(is_at).map_or(Level::Changed, Level::At)
    }

    /// Put it at one of [`STEPS`], or off.
    pub fn put(&self, table: &mut Table, step: Option<usize>) {
        let Some(step) = step else {
            let off = part("off").and_then(|all| all.get(self.name)?.as_table());
            off.into_iter().flatten().for_each(|(key, value)| put(table, key, value.clone()));
            return;
        };
        for (key, values) in self.keys(table) {
            values.get(step).into_iter().for_each(|value| put(table, key, value.clone()));
        }
    }
}

fn is_now(table: &Table, key: &str, value: Option<&Value>) -> bool {
    value.zip(now(table, key)).is_some_and(|(value, now)| same(value, now))
}

/// The preset the file names, whatever was changed after it.
fn preset_named(table: &Table) -> Option<usize> {
    PRESETS.iter().position(|(name, _)| is_text(table, "appearance.quality", name))
}

/// The preset that is on; `None` when something in it was changed.
pub fn preset(table: &Table) -> Option<usize> {
    let named = preset_named(table)?;
    let whole = old_preset(table).is_none() && all().all(|quality| quality.level(table) == Level::At(named));
    whole.then_some(named)
}

/// Choose one of [`PRESETS`].
pub fn put_preset(table: &mut Table, step: usize) {
    // What an older preset stood for besides quality stays as it was.
    for (key, value) in old_preset(table).into_iter().flatten() {
        if yields(table, key, value) {
            continue;
        }
        table.entry(key).or_insert_with(|| value.clone());
    }
    put(table, "graphics_preset", "custom".into());
    put(table, "appearance.quality", PRESETS[step].0.into());
    all().for_each(|quality| quality.put(table, Some(step)));
}

/// Which of [`RAYS`] is on; `None` for a mix. `asked`: the game is started with rays whatever its file says.
pub fn rays(table: &Table, asked: bool) -> Option<usize> {
    if !asked && is_text(table, RAY_SWITCH, "off") {
        return Some(0);
    }
    let keys = part("rays")?;
    let unused = |key: &str| key == RAY_SWITCH || (key == BOUNCES.0 && !is_text(table, BOUNCES.1, "true"));
    (0..RAYS.len()).find(|mode| {
        keys.iter()
            .filter(|(key, _)| !unused(key.as_str()))
            .all(|(key, values)| is_now(table, key, values.as_array().and_then(|values| values.get(*mode))))
    })
}

/// Choose one of [`RAYS`].
pub fn put_rays(table: &mut Table, mode: usize) {
    for (key, values) in part("rays").into_iter().flatten() {
        let value = values.as_array().and_then(|values| values.get(mode));
        value.into_iter().for_each(|value| put(table, key, value.clone()));
    }
}

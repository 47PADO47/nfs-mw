//! The `[custom_hud]` and `[hud_extras]` tables of the config file. The HUD's on/off switch stays the separate top-level
//! `hud` key.
//!
//! **`[hud_extras]`** holds what the HUD adds to the original's: the preset, the notifications, the HUD's own sounds and the
//! world markers. The first three keys once lived in `[custom_hud]`, with their extras on by default, and the settings
//! menu wrote every key there on each save. So a value there does not say that the player chose it: it is not read, and
//! it is left in the file for an older build that shares it. The one old value that is a choice is `preset = "advanced"`,
//! which was never the default; it still counts while `[hud_extras]` says nothing.

use std::str::FromStr;

use toml::{Table, Value};

use super::{HudLayer, HudPreset};

/// The keys of the tables.
const KEY: &str = "custom_hud";
const EXTRAS: &str = "hud_extras";
/// The options that stand in `[hud_extras]`.
const IN_EXTRAS: [&str; 4] = ["preset", "world_markers", "notifications", "sounds"];

/// The options of the two tables. Each key is read on its own: one of the wrong kind is reported and left unset, the
/// others still apply. Numbers are clamped later, by `HudSettings::from_layer`.
pub fn read(table: &Table, origin: &str) -> HudLayer {
    let empty = Table::new();
    let section = |key: &str| table.get(key).and_then(Value::as_table).unwrap_or(&empty);
    let (section, extras) = (section(KEY), section(EXTRAS));
    HudLayer {
        preset: choice(extras, origin, "preset").or_else(|| old_preset(section)),
        scale: number(section, origin, "scale"),
        opacity: number(section, origin, "opacity"),
        text_size: number(section, origin, "text_size"),
        map_mode: choice(section, origin, "map_mode"),
        map_opacity: number(section, origin, "map_opacity"),
        map_zoom: number(section, origin, "map_zoom"),
        advanced_telemetry: boolean(section, origin, "advanced_telemetry"),
        world_markers: boolean(extras, origin, "world_markers"),
        race_info: boolean(section, origin, "race_info"),
        pursuit_info: boolean(section, origin, "pursuit_info"),
        free_roam_extras: boolean(section, origin, "free_roam_extras"),
        notifications: choice(extras, origin, "notifications"),
        sounds: boolean(extras, origin, "sounds"),
        high_contrast: boolean(section, origin, "high_contrast"),
        palette: choice(section, origin, "palette"),
        motion_reduction: boolean(section, origin, "motion_reduction"),
        camera_shake: number(section, origin, "camera_shake"),
        fov_intensity: number(section, origin, "fov_intensity"),
        haptics: boolean(section, origin, "haptics"),
        hud_volume: number(section, origin, "hud_volume"),
    }
}

/// The preset an older build's `[custom_hud]` chose, where that was a choice.
fn old_preset(section: &Table) -> Option<HudPreset> {
    let advanced = section.get("preset").and_then(Value::as_str) == Some("advanced");
    advanced.then_some(HudPreset::Advanced)
}

/// Reads `key` through `convert`; a value of the wrong kind is reported and ignored.
fn field<T>(section: &Table, origin: &str, key: &str, convert: impl Fn(&Value) -> Result<T, String>) -> Option<T> {
    convert(section.get(key)?).map_err(|e| log::warn!("{origin}: ignoring the HUD option `{key}`: {e}")).ok()
}

fn number(section: &Table, origin: &str, key: &str) -> Option<f32> {
    field(section, origin, key, |v| {
        let n = match v {
            Value::Integer(n) => *n as f64,
            Value::Float(f) => *f,
            _ => return Err("expected a number".to_owned()),
        };
        match n.is_finite() {
            true => Ok(n as f32),
            false => Err("expected a finite number".to_owned()),
        }
    })
}

fn boolean(section: &Table, origin: &str, key: &str) -> Option<bool> {
    field(section, origin, key, |v| v.as_bool().ok_or_else(|| "expected true or false".to_owned()))
}

fn choice<T: FromStr<Err = String>>(section: &Table, origin: &str, key: &str) -> Option<T> {
    field(section, origin, key, |v| T::from_str(v.as_str().ok_or_else(|| "expected a string".to_owned())?))
}

/// Puts the options `changes` sets into their tables in `table`, keeping the rest of the file. A value under a table's key
/// that is not a table is left alone rather than overwritten.
pub fn merge_into(table: &mut Table, changes: &HudLayer) {
    for (key, value) in entries(changes) {
        let name = match IN_EXTRAS.contains(&key) {
            true => EXTRAS,
            false => KEY,
        };
        let entry = table.entry(name).or_insert_with(|| Value::Table(Table::new()));
        let Some(section) = entry.as_table_mut() else { continue };
        section.insert(key.to_owned(), value);
    }
}

/// The keys and values a layer sets, in the order the tables list them.
fn entries(l: &HudLayer) -> Vec<(&'static str, Value)> {
    let text = |v: Option<String>| v.map(Value::String);
    let float = |v: Option<f32>| v.map(|v| Value::Float(f64::from(v)));
    let flag = |v: Option<bool>| v.map(Value::Boolean);
    let all = [
        ("preset", text(l.preset.map(|v| v.to_string()))),
        ("scale", float(l.scale)),
        ("opacity", float(l.opacity)),
        ("text_size", float(l.text_size)),
        ("map_mode", text(l.map_mode.map(|v| v.to_string()))),
        ("map_opacity", float(l.map_opacity)),
        ("map_zoom", float(l.map_zoom)),
        ("advanced_telemetry", flag(l.advanced_telemetry)),
        ("world_markers", flag(l.world_markers)),
        ("race_info", flag(l.race_info)),
        ("pursuit_info", flag(l.pursuit_info)),
        ("free_roam_extras", flag(l.free_roam_extras)),
        ("notifications", text(l.notifications.map(|v| v.to_string()))),
        ("sounds", flag(l.sounds)),
        ("high_contrast", flag(l.high_contrast)),
        ("palette", text(l.palette.map(|v| v.to_string()))),
        ("motion_reduction", flag(l.motion_reduction)),
        ("camera_shake", float(l.camera_shake)),
        ("fov_intensity", float(l.fov_intensity)),
        ("haptics", flag(l.haptics)),
        ("hud_volume", float(l.hud_volume)),
    ];
    all.into_iter().filter_map(|(key, value)| Some((key, value?))).collect()
}

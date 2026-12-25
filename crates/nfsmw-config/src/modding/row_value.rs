//! The value of a mod's row or setting: what its kind lets it be, and how the config file keeps it ([`super::menu_store`]).

use blackbox_modding::host::MenuKind;
use toml::Value;

/// The value a row of `kind` takes for `value`: a toggle is 0 or 1, a slider is within its range (a step snaps it to
/// the grid), a list is one of its indices, and a button has none (0).
pub fn fit(kind: &MenuKind, value: f32) -> f32 {
    match kind {
        MenuKind::Toggle => f32::from(u8::from(value >= 0.5)),
        MenuKind::Slider { min, max, step } => {
            let clamped = value.clamp(*min, *max);
            match *step > 0.0 {
                true => (min + ((clamped - min) / step).round() * step).clamp(*min, *max),
                false => clamped,
            }
        }
        MenuKind::List { choices } => value.round().clamp(0.0, choices.len().saturating_sub(1) as f32),
        MenuKind::Button => 0.0,
    }
}

/// The value as the config file keeps it: a boolean for a toggle, an integer for a list, a float for a slider.
pub fn saved_value(kind: &MenuKind, value: f32) -> Value {
    match kind {
        MenuKind::Toggle => Value::Boolean(value >= 0.5),
        MenuKind::List { .. } => Value::Integer(value as i64),
        MenuKind::Slider { .. } | MenuKind::Button => Value::Float(f64::from(value)),
    }
}

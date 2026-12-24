//! The settings a mod declares in its manifest (`[[setting]]` of `mod.toml`), and the conditions its content puts on them
//! (`when = "..."`). A mod needs no code for either: the host shows the settings, keeps the player's values and asks the
//! conditions.

use serde::Deserialize;

use super::manifest::ManifestError;
use super::options::is_plain_id;
use super::{MAX_CHOICES, MenuKind};

/// The most settings one mod declares.
pub const MAX_SETTINGS: usize = 64;
/// The longest label or choice, in bytes, and the longest help text.
const MAX_LABEL_BYTES: usize = 128;
const MAX_HELP_BYTES: usize = 512;

/// One declared setting.
#[derive(Debug, Clone, PartialEq)]
pub struct Setting {
    /// Unique in the mod; the value is kept under it.
    pub id: String,
    /// The text of the row, or a message id of the mod's catalogue.
    pub label: String,
    /// What the setting does, in a sentence. May be empty.
    pub help: String,
    pub kind: MenuKind,
    /// 0 or 1 for a toggle, the number of a slider, the position of a list's choice.
    pub default: f32,
}

/// `[[setting]]` as it is written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawSetting {
    id: String,
    label: String,
    #[serde(default)]
    help: String,
    kind: RawKind,
    default: Option<RawDefault>,
    min: Option<f32>,
    max: Option<f32>,
    step: Option<f32>,
    choices: Option<Vec<String>>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum RawKind {
    Toggle,
    Slider,
    List,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawDefault {
    On(bool),
    Number(f32),
    Choice(String),
}

/// The checked `[[setting]]` entries, in the order they are written.
pub(super) fn settings(raw: Vec<RawSetting>) -> Result<Vec<Setting>, ManifestError> {
    if raw.len() > MAX_SETTINGS {
        return Err(refused("", "a mod declares at most 64 settings"));
    }
    let mut out: Vec<Setting> = Vec::with_capacity(raw.len());
    for entry in raw {
        let setting = check(entry)?;
        if out.iter().any(|known| known.id == setting.id) {
            return Err(refused(&setting.id, "the id is used twice"));
        }
        out.push(setting);
    }
    Ok(out)
}

fn refused(id: &str, reason: &'static str) -> ManifestError {
    ManifestError::InvalidSetting { id: id.to_owned(), reason }
}

fn is_text(text: &str, most: usize) -> bool {
    text.len() <= most && !text.chars().any(char::is_control)
}

fn check(raw: RawSetting) -> Result<Setting, ManifestError> {
    let bad = |reason| refused(&raw.id, reason);
    if !is_plain_id(&raw.id) {
        return Err(bad("the id is a-z, 0-9, `_`, `.` and `-`"));
    }
    if raw.label.trim().is_empty() || !is_text(&raw.label, MAX_LABEL_BYTES) {
        return Err(bad("the label is 1 to 128 bytes of plain text"));
    }
    if !is_text(&raw.help, MAX_HELP_BYTES) {
        return Err(bad("the help is at most 512 bytes of plain text"));
    }
    let numbers = raw.min.is_some() || raw.max.is_some() || raw.step.is_some();
    if (numbers && raw.kind != RawKind::Slider) || (raw.choices.is_some() && raw.kind != RawKind::List) {
        return Err(bad("`min`, `max` and `step` belong to a slider, `choices` to a list"));
    }
    let (kind, default) = match raw.kind {
        RawKind::Toggle => (MenuKind::Toggle, toggle_default(&raw)?),
        RawKind::Slider => slider(&raw)?,
        RawKind::List => list(&raw)?,
    };
    Ok(Setting { id: raw.id, label: raw.label, help: raw.help, kind, default })
}

fn toggle_default(raw: &RawSetting) -> Result<f32, ManifestError> {
    match raw.default {
        None | Some(RawDefault::On(false)) => Ok(0.0),
        Some(RawDefault::On(true)) => Ok(1.0),
        _ => Err(refused(&raw.id, "the default of a toggle is true or false")),
    }
}

fn slider(raw: &RawSetting) -> Result<(MenuKind, f32), ManifestError> {
    let bad = |reason| refused(&raw.id, reason);
    let (min, max, step) = (raw.min.unwrap_or(0.0), raw.max.unwrap_or(1.0), raw.step.unwrap_or(0.0));
    if ![min, max, step].iter().all(|number| number.is_finite()) || min >= max || step < 0.0 {
        return Err(bad("a slider needs `min` below `max` and a `step` that is not negative"));
    }
    let default = match raw.default {
        None => max,
        Some(RawDefault::Number(number)) if (min..=max).contains(&number) => number,
        _ => return Err(bad("the default of a slider is a number in its range")),
    };
    Ok((MenuKind::Slider { min, max, step }, default))
}

fn list(raw: &RawSetting) -> Result<(MenuKind, f32), ManifestError> {
    let bad = |reason| refused(&raw.id, reason);
    let choices = raw.choices.clone().unwrap_or_default();
    if !(2..=MAX_CHOICES).contains(&choices.len()) {
        return Err(bad("a list needs two choices or more, and not too many"));
    }
    if choices.iter().any(|choice| choice.trim().is_empty() || !is_text(choice, MAX_LABEL_BYTES)) {
        return Err(bad("a choice is 1 to 128 bytes of plain text"));
    }
    let default = match &raw.default {
        None => 0,
        Some(RawDefault::Choice(name)) => {
            position(&choices, name).ok_or_else(|| bad("the default of a list is one of its choices"))?
        }
        _ => return Err(bad("the default of a list is one of its choices")),
    };
    Ok((MenuKind::List { choices }, default as f32))
}

fn position(choices: &[String], name: &str) -> Option<usize> {
    choices.iter().position(|choice| choice.eq_ignore_ascii_case(name.trim()))
}

/// A condition on one of the mod's settings, as content writes it:
///
/// - `"graffiti"`: a toggle that is on, a slider above its lowest value, a list that is not at its first choice;
/// - `"!graffiti"`: the opposite;
/// - `"style = Neon"`, `"style != Neon"`: a list at that choice, or at any other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Condition {
    pub setting: String,
    /// The choice asked for; `None` asks whether the setting is on.
    choice: Option<String>,
    not: bool,
}

impl Condition {
    /// Read a condition. `None` when the text is not one.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (setting, choice, not) = match text.split_once('=') {
            Some((left, right)) => {
                let bare = left.strip_suffix('!');
                (bare.unwrap_or(left), Some(right.trim().to_owned()), bare.is_some())
            }
            None => (text.trim_start_matches('!'), None, text.starts_with('!')),
        };
        let setting = setting.trim();
        let whole = is_plain_id(setting) && choice.as_ref().is_none_or(|choice| !choice.is_empty());
        whole.then(|| Self { setting: setting.to_owned(), choice, not })
    }

    /// Why the condition does not fit the settings the mod declares, if it does not.
    pub fn problem(&self, settings: &[Setting]) -> Option<String> {
        let Some(setting) = settings.iter().find(|setting| setting.id == self.setting) else {
            return Some(format!("the mod declares no setting {:?}", self.setting));
        };
        let choice = self.choice.as_ref()?;
        match &setting.kind {
            MenuKind::List { choices } if position(choices, choice).is_some() => None,
            MenuKind::List { .. } => Some(format!("the setting {:?} has no choice {choice:?}", self.setting)),
            _ => Some(format!("the setting {:?} is not a list, so it has no choices", self.setting)),
        }
    }

    /// Whether the condition holds while its setting, of `kind`, has `value`.
    pub fn holds(&self, kind: &MenuKind, value: f32) -> bool {
        let is = match (&self.choice, kind) {
            (Some(name), MenuKind::List { choices }) => position(choices, name) == Some(value.round() as usize),
            (Some(_), _) => false,
            (None, MenuKind::Slider { min, .. }) => value > *min,
            (None, _) => value >= 0.5,
        };
        is != self.not
    }
}

#[cfg(test)]
#[path = "setting_tests.rs"]
mod tests;

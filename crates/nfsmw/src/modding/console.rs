//! The `mods` console command: one line per mod with its state, `mods <id>` for one mod, `mods who <name>` for who changes something.

use blackbox_modding::host::{ModSummary, Rejected};

use super::Mods;
use super::manager::Row;

/// What `mods` with these words prints.
pub fn answer(mods: Option<&Mods>, words: &[String]) -> Result<String, String> {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match (words.as_slice(), mods) {
        ([], mods) => Ok(listing(mods)),
        (_, None) => Err("no mods: the game was started without them".to_owned()),
        (["who"], _) => Err("usage: mods who <file, model or texture>".to_owned()),
        (["who", name @ ..], Some(mods)) => Ok(who(mods, &name.join(" "))),
        ([id], Some(mods)) => about(mods, id),
        ([id, "on"], Some(mods)) => switch(mods, id, true),
        ([id, "off"], Some(mods)) => switch(mods, id, false),
        ([id, setting @ .., value], Some(mods)) => set(mods, id, &setting.join(" "), value),
    }
}

/// Which mods change the file, model or texture `name`, and which of them the game uses.
fn who(mods: &Mods, name: &str) -> String {
    const LINES: usize = 40;
    let mut lines = mods.changes().who(name);
    let more = lines.len().saturating_sub(LINES);
    lines.truncate(LINES);
    if more > 0 {
        lines.push(format!("and {more} more files"));
    }
    let sets = mods.bridge().who_replaces(name);
    let used = sets.iter().rposition(|(_, on)| *on);
    lines.extend(sets.iter().enumerate().map(|(at, (label, on))| match (Some(at) == used, on) {
        (true, _) => format!("{label} replaces it"),
        (_, true) => format!("{label} replaces it too, but another mod goes first"),
        (_, false) => format!("{label} would replace it, but is off"),
    }));
    match lines.is_empty() {
        true => format!("no mod changes {name:?}: it is the game's own, or there is none of that name"),
        false => lines.join("\n"),
    }
}

/// The place in the manager's list of the mod named by its id, or by a part of it only one mod has.
pub(super) fn find(rows: &[Row], id: &str) -> Result<usize, String> {
    if let Some(at) = rows.iter().position(|row| row.id == id) {
        return Ok(at);
    }
    let named: Vec<usize> = (0..rows.len()).filter(|&at| rows[at].id.contains(id)).collect();
    match named.as_slice() {
        [at] => Ok(*at),
        [] => Err(format!("no mod is called {id:?}")),
        several => {
            let ids: Vec<&str> = several.iter().map(|&at| rows[at].id.as_str()).collect();
            Err(format!("{id:?} can be {}", ids.join(", ")))
        }
    }
}

/// Switch a mod on or off, as the Mods panel does.
fn switch(mods: &Mods, id: &str, on: bool) -> Result<String, String> {
    let rows = mods.manager().rows();
    let at = find(&rows, id)?;
    let row = &rows[at];
    let word = if on { "on" } else { "off" };
    if row.enabled == on {
        return Err(format!("{} is {word} already", row.id));
    }
    mods.switch(at)?;
    Ok(match row.live {
        true => format!("{} is {word}", row.id),
        false => format!("{} is {word} when the game starts again", row.id),
    })
}

/// Give the setting of a mod called `label` a value: a number, `on` or `off`.
fn set(mods: &Mods, id: &str, label: &str, value: &str) -> Result<String, String> {
    let rows = mods.manager().rows();
    let id = &rows[find(&rows, id)?].id;
    let value = match value {
        "on" => 1.0,
        "off" => 0.0,
        number => number.parse().map_err(|_| format!("{number:?} is not a number, on or off"))?,
    };
    let named = |setting: &super::RowInfo| setting.owner == *id && setting.label.eq_ignore_ascii_case(label);
    let setting = super::menu_rows(mods.bridge()).into_iter().find(|setting| named(setting));
    let handle = setting.ok_or_else(|| format!("{id} has no setting called {label:?}"))?.handle;
    super::choose_menu_row(mods.bridge(), handle, value);
    let now = super::menu_rows(mods.bridge()).into_iter().find(|setting| setting.handle == handle);
    Ok(format!("{label}: {}", now.map_or(value, |setting| setting.value)))
}

/// Everything about one mod.
fn about(mods: &Mods, id: &str) -> Result<String, String> {
    let rows = mods.manager().rows();
    let row = &rows[find(&rows, id)?];
    let state = match (row.loaded, row.enabled, &row.reason) {
        (true, true, _) => "running".to_owned(),
        (true, false, _) => "running, off after a restart".to_owned(),
        (false, true, Some(reason)) => format!("not running: {reason}"),
        (false, true, None) => "on after a restart".to_owned(),
        (false, false, _) => "off".to_owned(),
    };
    let mut lines = vec![format!("{} ({} {})", row.title, row.id, row.version), state];
    lines.extend((!row.about.is_empty()).then(|| row.about.clone()));
    lines.push(match row.live {
        true => "its switch takes effect at once".to_owned(),
        false => "its switch takes effect after a restart".to_owned(),
    });
    lines.extend(mods.needs(&row.id).into_iter().map(|need| need.text));
    let settings = super::menu_rows(mods.bridge());
    let own = settings.iter().filter(|setting| setting.owner == row.id);
    lines.extend(own.map(|setting| format!("setting {}: {}", setting.label, setting.value)));
    let (models, textures) = mods.bridge().replacement_counts(&row.id);
    let files = mods.changes().of(&row.id);
    let stock = files.iter().filter(|file| file.stock).count();
    lines.push(format!("replaces {models} models and {textures} textures of the game"));
    lines.push(format!("ships {} files, {stock} in place of the game's own", files.len()));
    let lost = files.iter().filter_map(|file| Some((file, file.loses_to.as_ref()?)));
    lines.extend(lost.take(20).map(|(file, winner)| format!("not used: {} (from {winner})", file.path.to_uppercase())));
    Ok(lines.join("\n"))
}

/// What the `mods` command prints for the mods the game was started with.
pub fn listing(mods: Option<&Mods>) -> String {
    let Some(mods) = mods else {
        return "no mods: the game was started without them".to_owned();
    };
    // A mod that is switched at once is loaded while it is off.
    let (off, on): (Vec<_>, Vec<_>) =
        mods.loaded().into_iter().partition(|summary| mods.bridge().is_parked(&summary.id));
    let mut text = lines(&on, mods.rejected());
    for summary in off {
        text.push_str(&format!("\n{} {} off", summary.id, summary.version));
    }
    text
}

/// One line per loaded mod (`id version state`), then one per refused mod with its reason. Empty lists say so.
pub fn lines(loaded: &[ModSummary], rejected: &[Rejected]) -> String {
    if loaded.is_empty() && rejected.is_empty() {
        return "no mods found in the mods folders".to_owned();
    }
    let mut lines: Vec<String> = loaded.iter().map(loaded_line).collect();
    lines.extend(rejected.iter().map(Rejected::summary));
    lines.join("\n")
}

/// The mods' console commands for `help`, as (usage, description) pairs. None without mods.
pub fn help_entries(mods: Option<&Mods>) -> Vec<(String, String)> {
    mods.map_or_else(Vec::new, Mods::command_help)
}

/// Whether a loaded mod registered a console command called `name` (lower case).
pub fn has_command(mods: Option<&Mods>, name: &str) -> bool {
    mods.is_some_and(|mods| mods.has_command(name))
}

/// Run a mod's console command, and give its output or its error.
pub fn run_command(mods: Option<&Mods>, name: &str, args: &[&str]) -> Result<String, String> {
    let Some(mods) = mods else {
        return Err(format!("unknown command {name:?}"));
    };
    mods.run_command(name, args)
}

fn loaded_line(summary: &ModSummary) -> String {
    if summary.quarantined {
        return format!("{} {} quarantined after {} faults", summary.id, summary.version, summary.faults);
    }
    format!("{} {} loaded", summary.id, summary.version)
}

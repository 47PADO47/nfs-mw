//! Short commands that stand for the longer ones they run.

/// The commands for `help` and Tab: usage and description.
pub const SHORTCUTS: [(&str, &str); 6] = [
    (
        "shot [cam=...] [car=...] [at=...] [time=...] [clouds=...] [rain=...] [wet=...]",
        "this view as one line; paste such a line, whole or in part, to go back to it (same camera, car, place and weather)",
    ),
    (
        "screenshot [file] [all]",
        "a picture without the panels (all: with them); its file keeps the shot line, and `shot <file.png>` goes back to it",
    ),
    (
        "spawn <car> [meters] [parked|oncoming] [red|blue|white|black|#RRGGBB]",
        "put any car of the install on the road ahead, driving or parked, in its own colors or another; a police car that drives joins a running pursuit",
    ),
    ("time <0-24|dawn|noon|dusk|night>", "the hour of the day"),
    ("weather <clear|cloudy|rain|location>", "clouds, rain and wet roads together; location: what the map says"),
    ("heat <1-10|off>", "hold the pursuit heat at a level; off lets it go"),
];

/// The lines a shortcut stands for; `None` for any other command.
pub(super) fn expand(name: &str, args: &[&str]) -> Option<Result<Vec<String>, String>> {
    let lines = match (name, args) {
        ("time", [hour]) => Ok(vec![format!("environment hour {}", hour_of(hour))]),
        ("weather", [kind]) => weather(kind),
        ("heat", ["off"]) => Ok(vec!["extra testing lock_heat off".to_owned()]),
        ("heat", [level]) => Ok(vec![format!("extra testing heat {level}"), "extra testing lock_heat on".to_owned()]),
        ("time" | "weather" | "heat", _) => {
            let usage = SHORTCUTS.iter().find(|(usage, _)| usage.split(' ').next() == Some(name));
            Err(format!("usage: {}", usage.map_or(name, |(usage, _)| *usage)))
        }
        _ => return None,
    };
    Some(lines)
}

fn hour_of(word: &str) -> &str {
    match word {
        "dawn" => "6",
        "noon" => "12",
        "dusk" => "18",
        "night" => "22",
        hour => hour,
    }
}

fn weather(kind: &str) -> Result<Vec<String>, String> {
    let [clouds, rain, wet] = match kind {
        "clear" => ["0", "0", "0"],
        "cloudy" => ["0.8", "0", "0"],
        "rain" => ["1", "1", "1"],
        "location" => ["location", "off", "rain"],
        _ => return Err("the weather is clear, cloudy, rain or location".to_owned()),
    };
    Ok(vec![
        format!("environment clouds {clouds}"),
        format!("environment rain {rain}"),
        format!("environment wet {wet}"),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(name: &str, args: &[&str]) -> Vec<String> {
        expand(name, args).unwrap().unwrap()
    }

    #[test]
    fn shortcuts_stand_for_the_long_commands() {
        assert_eq!(lines("time", &["dusk"]), ["environment hour 18"]);
        assert_eq!(lines("time", &["7.5"]), ["environment hour 7.5"]);
        assert_eq!(lines("weather", &["clear"])[1], "environment rain 0");
        assert_eq!(lines("heat", &["5"]), ["extra testing heat 5", "extra testing lock_heat on"]);
        assert_eq!(lines("heat", &["off"]), ["extra testing lock_heat off"]);
    }

    #[test]
    fn a_wrong_one_says_how_and_any_other_name_is_not_ours() {
        assert!(expand("time", &[]).unwrap().unwrap_err().starts_with("usage: time"));
        assert!(expand("weather", &["snow"]).unwrap().is_err());
        assert!(expand("drive", &[]).is_none());
    }
}

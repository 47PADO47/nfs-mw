//! The `vehicle`, `gear` and `devtools` console commands as plain data: text in, [`DevCommand`] out. `dev_cmd.rs` runs them.

use crate::devtools::hud_scenarios::HudScenario;
use crate::devtools::pad_nav::Button;
use crate::devtools::panels::Panel;
use crate::garage::rider_gear::Part;

use crate::devtools::shot::Shot;

/// A command of the developer tools themselves.
#[derive(Debug, Clone, PartialEq)]
pub enum DevCommand {
    Vehicle(VehicleCommand),
    Gear(GearCommand),
    Devtools(DevtoolsCommand),
    /// Say the shot line of this view, or go back to another (`devtools/shot.rs`).
    Shot(Option<Shot>),
    /// Go back to the view of a picture, from the line in its file.
    ShotOf(String),
    /// Take a picture: its file, and whether the panels stay out of it.
    Picture {
        file: Option<String>,
        clean: bool,
    },
    Spawn {
        car: String,
        /// The metres ahead and the way it drives, as `traffic spawn` takes them.
        place: Vec<String>,
    },
    /// The HUD fixture a `--hud-scenario` run shows from now on.
    Scenario(HudScenario),
    /// Switch varied walls and decals, to compare them.
    Surfaces {
        walls: bool,
        decals: bool,
    },
    /// Switch the parts of the ray-traced reflections, to compare them.
    Rays(blackbox_gfx::experiments::RayParts),
    /// Switch the parts of the city at night, to compare them.
    Night {
        signs: bool,
        lamps: bool,
        glow: bool,
        road: bool,
        /// The puddles and lamp streaks of wet sidewalks.
        walks: bool,
    },
    /// The lines a shortcut stands for.
    Lines(Vec<String>),
}

/// `vehicle ...`: what the vehicle on show can change (`garage::options`).
#[derive(Debug, Clone, PartialEq)]
pub enum VehicleCommand {
    Slots,
    Set {
        slot: String,
        choice: String,
    },
    Reset,
    Groups,
    /// `Some(true)`: on, `Some(false)`: off, `None`: back to stock.
    Group {
        name: String,
        on: Option<bool>,
    },
    Color(Option<[u8; 3]>),
    /// Open the vehicle panel.
    Panel,
}

/// `gear ...`: the rider's helmet, suit, gloves, boots and body.
#[derive(Debug, Clone, PartialEq)]
pub enum GearCommand {
    List,
    Set { part: Part, choice: String },
    Stock,
}

/// `devtools ...`: the panels, without the keyboard.
#[derive(Debug, Clone, PartialEq)]
pub enum DevtoolsCommand {
    /// A panel, on the page of this name.
    Open(Panel, Option<String>),
    Close,
    /// A controller button pressed once, for tests and screenshots.
    Press(Button),
}

/// The commands for `help` and Tab: usage and description.
pub const DEV_COMMANDS: [(&str, &str); 13] = [
    ("surfaces <all|walls|decals|off>", "switch varied surfaces and decals to compare them (F8, Materials)"),
    (
        "rays <all|off|[distance] [cars] [signs] [road]>",
        "switch the parts of the ray-traced reflections to compare them",
    ),
    (
        "night <all|off|[signs] [lamps] [glow] [road] [walks]>",
        "switch the lights of the city at night to compare them (F8, Lighting and Sky)",
    ),
    (
        "vehicle [slots]",
        "the slots of the vehicle on show with their numbered choices, from its own data (components or categories)",
    ),
    (
        "vehicle set <slot> <number|id|name|stock|none>",
        "fit a choice of a slot at once: a number of `vehicle slots`, a component id, a part of its name",
    ),
    ("vehicle reset", "every slot back to stock and the body paint to the vehicle's own"),
    ("vehicle groups", "the groups of slots, which of them can be switched, and what the vehicle's data lacks"),
    ("vehicle group <name> <on|off|stock>", "switch a group of optional equipment, or put the group back to stock"),
    ("vehicle color <RRGGBB|stock>", "the body color of a vehicle that can be repainted"),
    ("vehicle panel", "open the vehicle panel (F11)"),
    (
        "gear [list] | set <part> <number|id|name|stock> | stock",
        "the rider's gear: list it, change one part (body, helmet, suit, gloves, boots), take it all off; kept in the profile",
    ),
    (
        "devtools [menu|vehicle|mods|console|lab|extra|garage|close|press <up|down|left|right|a|b|x|lb|rb|lt|rt>] [page]",
        "open a developer panel, on a page of it (devtools lab shadows), close them, or press a controller button",
    ),
    ("scenario <name>", "in a --hud-scenario run, show another HUD fixture (racing, search, map-compact...)"),
];

/// Parses `name` (lower case) and its arguments when `name` is one of these commands; `None` for any other name.
pub fn parse(name: &str, args: &[&str]) -> Option<Result<DevCommand, String>> {
    match name {
        "vehicle" => Some(vehicle(args).map(DevCommand::Vehicle)),
        "gear" => Some(gear(args).map(DevCommand::Gear)),
        "devtools" => Some(devtools(args).map(DevCommand::Devtools)),
        "shot" => Some(shot(args)),
        "screenshot" => Some(Ok(picture(args))),
        "spawn" => Some(spawn(args)),
        "scenario" => Some(args.join("-").parse().map(DevCommand::Scenario)),
        "surfaces" => Some(surfaces(args)),
        "night" => Some(night(args)),
        "rays" => Some(rays(args)),
        _ => super::shortcuts::expand(name, args).map(|lines| lines.map(DevCommand::Lines)),
    }
}

/// `screenshot [file] [all]`; the name may have spaces in it.
fn picture(args: &[&str]) -> DevCommand {
    let (name, clean) = match args {
        [name @ .., "all"] => (name, false),
        name => (name, true),
    };
    DevCommand::Picture { file: (!name.is_empty()).then(|| name.join(" ")), clean }
}

fn shot(args: &[&str]) -> Result<DevCommand, String> {
    if args.is_empty() {
        return Ok(DevCommand::Shot(None));
    }
    if args.last().is_some_and(|word| word.to_ascii_lowercase().ends_with(".png")) {
        return Ok(DevCommand::ShotOf(args.join(" ")));
    }
    let shot = Shot::parse(args)?;
    crate::devtools::shot::check(&shot)?;
    Ok(DevCommand::Shot(Some(shot)))
}

fn surfaces(args: &[&str]) -> Result<DevCommand, String> {
    let (walls, decals) = match args {
        ["all"] => (true, true),
        ["walls"] => (true, false),
        ["decals"] => (false, true),
        ["off"] => (false, false),
        _ => return Err("usage: surfaces <all|walls|decals|off>".into()),
    };
    Ok(DevCommand::Surfaces { walls, decals })
}

/// `rays all`, `rays off`, or the parts that stay on.
fn rays(args: &[&str]) -> Result<DevCommand, String> {
    const PARTS: [&str; 6] = ["all", "off", "distance", "cars", "signs", "road"];
    if args.is_empty() || args.iter().any(|word| !PARTS.contains(word)) {
        return Err("usage: rays <all|off|[distance] [cars] [signs] [road]>".into());
    }
    let on = |part| args.contains(&"all") || args.contains(&part);
    Ok(DevCommand::Rays(blackbox_gfx::experiments::RayParts {
        distance: on("distance"),
        cars: on("cars"),
        signs: on("signs"),
        road: on("road"),
    }))
}

/// `night all`, `night off`, or the parts that stay on.
fn night(args: &[&str]) -> Result<DevCommand, String> {
    const PARTS: [&str; 7] = ["all", "off", "signs", "lamps", "glow", "road", "walks"];
    if args.is_empty() || args.iter().any(|word| !PARTS.contains(word)) {
        return Err("usage: night <all|off|[signs] [lamps] [glow] [road] [walks]>".into());
    }
    let on = |part| args.contains(&"all") || args.contains(&part);
    Ok(DevCommand::Night {
        signs: on("signs"),
        lamps: on("lamps"),
        glow: on("glow"),
        road: on("road"),
        walks: on("walks"),
    })
}

fn spawn(args: &[&str]) -> Result<DevCommand, String> {
    let [car, place @ ..] = args else { return Err("usage: spawn <car> [meters] [parked] [oncoming] [color]".into()) };
    let place = place.iter().map(|word| (*word).to_owned()).collect();
    Ok(DevCommand::Spawn { car: (*car).to_owned(), place })
}

const VEHICLE_USAGE: &str = "usage: vehicle [slots | set <slot> <choice> | reset | groups | group <name> on|off|stock | color <RRGGBB|stock> | panel]";

fn vehicle(args: &[&str]) -> Result<VehicleCommand, String> {
    match args {
        [] | ["slots"] => Ok(VehicleCommand::Slots),
        ["set", slot, choice @ ..] if !choice.is_empty() => {
            Ok(VehicleCommand::Set { slot: (*slot).to_owned(), choice: choice.join(" ") })
        }
        ["set", ..] => Err("usage: vehicle set <slot> <number|id|name|stock|none>".into()),
        ["reset"] => Ok(VehicleCommand::Reset),
        ["groups"] => Ok(VehicleCommand::Groups),
        ["group", name, state] => {
            let on = match *state {
                "on" => Some(true),
                "off" => Some(false),
                "stock" => None,
                _ => return Err("usage: vehicle group <name> <on|off|stock>".into()),
            };
            Ok(VehicleCommand::Group { name: (*name).to_owned(), on })
        }
        ["color" | "colour", value] => color(value).map(VehicleCommand::Color),
        ["panel"] => Ok(VehicleCommand::Panel),
        _ => Err(VEHICLE_USAGE.into()),
    }
}

fn color(value: &str) -> Result<Option<[u8; 3]>, String> {
    if value == "stock" {
        return Ok(None);
    }
    let hex = value.trim_start_matches('#');
    if hex.len() != 6 || !hex.is_ascii() {
        return Err("the color is RRGGBB or stock".into());
    }
    let number = u32::from_str_radix(hex, 16).map_err(|_| "the color is RRGGBB or stock".to_owned())?;
    Ok(Some([(number >> 16) as u8, (number >> 8) as u8, number as u8]))
}

const GEAR_USAGE: &str =
    "usage: gear [list] | gear set <body|helmet|suit|gloves|boots> <number|id|name|stock> | gear stock";

fn gear(args: &[&str]) -> Result<GearCommand, String> {
    match args {
        [] | ["list"] => Ok(GearCommand::List),
        ["stock"] => Ok(GearCommand::Stock),
        ["set", part, choice @ ..] if !choice.is_empty() => {
            let part =
                Part::of_key(part).ok_or_else(|| "the parts are body, helmet, suit, gloves and boots".to_owned())?;
            Ok(GearCommand::Set { part, choice: choice.join(" ") })
        }
        _ => Err(GEAR_USAGE.into()),
    }
}

const DEVTOOLS_USAGE: &str = "usage: devtools [menu|vehicle|console|lab|extra|garage] [page] | close | press <button>";

fn devtools(args: &[&str]) -> Result<DevtoolsCommand, String> {
    match args {
        [] => Ok(DevtoolsCommand::Open(Panel::Menu, None)),
        ["close"] => Ok(DevtoolsCommand::Close),
        ["press", button] => Button::of_word(button)
            .map(DevtoolsCommand::Press)
            .ok_or_else(|| "the buttons are up, down, left, right, a, b, x, lb, rb, lt and rt".to_owned()),
        [word, page @ ..] => {
            let panel = Panel::of_word(word).ok_or_else(|| DEVTOOLS_USAGE.to_owned())?;
            Ok(DevtoolsCommand::Open(panel, (!page.is_empty()).then(|| page.join(" "))))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(name: &str, args: &[&str]) -> DevCommand {
        parse(name, args).unwrap().unwrap()
    }

    #[test]
    fn ray_parts() {
        use blackbox_gfx::experiments::RayParts;
        assert_eq!(ok("rays", &["all"]), DevCommand::Rays(RayParts::default()));
        assert_eq!(ok("rays", &["off"]), DevCommand::Rays(RayParts::NONE));
        assert_eq!(ok("rays", &["cars"]), DevCommand::Rays(RayParts { cars: true, ..RayParts::NONE }));
        assert!(parse("rays", &[]).unwrap().is_err());
        assert!(parse("rays", &["paint"]).unwrap().is_err());
    }

    #[test]
    fn vehicle_commands() {
        assert_eq!(ok("vehicle", &[]), DevCommand::Vehicle(VehicleCommand::Slots));
        assert_eq!(
            ok("vehicle", &["set", "exhaust", "akrapovic", "completo"]),
            DevCommand::Vehicle(VehicleCommand::Set { slot: "exhaust".into(), choice: "akrapovic completo".into() })
        );
        assert_eq!(ok("vehicle", &["reset"]), DevCommand::Vehicle(VehicleCommand::Reset));
        assert_eq!(
            ok("vehicle", &["group", "road", "off"]),
            DevCommand::Vehicle(VehicleCommand::Group { name: "road".into(), on: Some(false) })
        );
        assert_eq!(
            ok("vehicle", &["group", "road", "stock"]),
            DevCommand::Vehicle(VehicleCommand::Group { name: "road".into(), on: None })
        );
        assert_eq!(
            ok("vehicle", &["color", "#FF8000"]),
            DevCommand::Vehicle(VehicleCommand::Color(Some([255, 128, 0])))
        );
        assert_eq!(ok("vehicle", &["colour", "stock"]), DevCommand::Vehicle(VehicleCommand::Color(None)));
        assert!(parse("vehicle", &["set", "exhaust"]).unwrap().is_err());
        assert!(parse("vehicle", &["color", "red"]).unwrap().is_err());
        assert!(parse("vehicle", &["group", "road", "maybe"]).unwrap().is_err());
        assert!(parse("vehicle", &["nonsense"]).unwrap().is_err());
    }

    #[test]
    fn gear_commands() {
        assert_eq!(ok("gear", &[]), DevCommand::Gear(GearCommand::List));
        assert_eq!(ok("gear", &["stock"]), DevCommand::Gear(GearCommand::Stock));
        assert_eq!(
            ok("gear", &["set", "helmet", "agv", "corsa"]),
            DevCommand::Gear(GearCommand::Set { part: Part::Helmet, choice: "agv corsa".into() })
        );
        assert!(parse("gear", &["set", "hat", "1"]).unwrap().is_err());
        assert!(parse("gear", &["set", "helmet"]).unwrap().is_err());
    }

    #[test]
    fn devtools_commands() {
        assert_eq!(ok("devtools", &[]), DevCommand::Devtools(DevtoolsCommand::Open(Panel::Menu, None)));
        assert_eq!(
            ok("devtools", &["vehicle", "rider", "gear"]),
            DevCommand::Devtools(DevtoolsCommand::Open(Panel::Vehicle, Some("rider gear".into())))
        );
        assert_eq!(ok("devtools", &["close"]), DevCommand::Devtools(DevtoolsCommand::Close));
        assert_eq!(ok("devtools", &["press", "a"]), DevCommand::Devtools(DevtoolsCommand::Press(Button::A)));
        assert!(parse("devtools", &["press", "z"]).unwrap().is_err());
        assert!(parse("devtools", &["nothing"]).unwrap().is_err());
        assert!(parse("car", &[]).is_none());
    }

    #[test]
    fn shot_and_spawn_commands() {
        assert_eq!(ok("shot", &[]), DevCommand::Shot(None));
        let DevCommand::Shot(Some(shot)) = ok("shot", &["time=12"]) else { panic!("a shot") };
        assert_eq!(shot.time, Some(12.0));
        assert!(parse("shot", &["nonsense"]).unwrap().is_err());
        assert_eq!(ok("shot", &["my", "bay.png"]), DevCommand::ShotOf("my bay.png".into()));
        assert_eq!(ok("screenshot", &[]), DevCommand::Picture { file: None, clean: true });
        let file = Some("bay".to_owned());
        assert_eq!(ok("screenshot", &["bay", "all"]), DevCommand::Picture { file, clean: false });
        let place = vec!["60".to_owned(), "parked".to_owned()];
        assert_eq!(ok("spawn", &["VAN", "60", "parked"]), DevCommand::Spawn { car: "VAN".into(), place });
        assert!(parse("spawn", &[]).unwrap().is_err());
        assert_eq!(ok("time", &["noon"]), DevCommand::Lines(vec!["environment hour 12".into()]));
    }
}

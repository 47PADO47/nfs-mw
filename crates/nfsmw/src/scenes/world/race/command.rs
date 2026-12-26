//! The `race` console command: list the races, start one, see the state, stop it.

use super::setup::RaceOptions;
use crate::career::race_event_id;
use crate::scenes::world::entry_zones::race_entry_sphere;
use crate::scenes::world::{WorldScene, space};
use crate::settings::DayTime;

const USAGE: &str = "usage: race list [filter] | race start <race> [laps=N] [opponents=N] [difficulty=N] [traffic=N] [heat=0-3] [time=NAME] [weather=NAME] [split=CAR] | race enter <race> | race preview <race> | race status | race stop | race mod [demo]";

/// Runs `race ...`.
pub(in crate::scenes::world) fn race_command(scene: &mut WorldScene, args: &[&str]) -> Result<String, String> {
    match args {
        ["list"] => list(scene, ""),
        ["list", filter] => list(scene, filter),
        ["status"] => Ok(scene.race_status()),
        ["mod", rest @ ..] => scene.try_mod_race(rest.contains(&"demo")),
        // Enter the marker directly, without the interactive event preview.
        ["enter", query] => {
            let data = scene.gameplay.clone().ok_or("the race data could not be read from the install")?;
            let name = super::start::resolve(&data, query)?.name.clone();
            scene.enter_stock_zone(crate::scenes::world::entry_zones::ZoneKind::Race, &name);
            Ok(scene.race_status())
        }
        // What Interact at its marker does: the page with the race's details, for an open career race.
        ["preview", query] => {
            let data = scene.gameplay.clone().ok_or("the race data could not be read from the install")?;
            let name = super::start::resolve(&data, query)?.name.clone();
            match scene.offer_road_event(&name) {
                true => Ok(format!("the details of {name}")),
                false => Err(format!("{name} is not a race of the career that is open now")),
            }
        }
        ["stop"] => match scene.abandon_race() {
            true => Ok("the race is over".into()),
            false => Err("no race is running".into()),
        },
        ["start", query, rest @ ..] => {
            let (split, rest): (Vec<&str>, Vec<&str>) = rest.iter().partition(|arg| arg.starts_with("split="));
            let options = parse_options(&rest)?;
            if let Some(setup) = split.first().map(|arg| split_setup(arg, scene)).transpose()? {
                scene.queued_split = Some(setup);
            }
            scene.start_race(query, options)
        }
        _ => Err(USAGE.into()),
    }
}

/// `split=CAR`: a split-screen race with the player's car and `CAR` for the second player, the keyboard and its arrow block.
/// The input seats are the front end's (`SplitInput`); the console starts the race only, for tests and screenshots.
fn split_setup(arg: &str, scene: &WorldScene) -> Result<super::SplitSetup, String> {
    let car = arg.trim_start_matches("split=").trim();
    if car.is_empty() {
        return Err("split= needs the second player's car, e.g. split=PORSCHE911".into());
    }
    let first =
        scene.players.lead().map_or_else(|| crate::scenes::world::DEFAULT_CAR.to_owned(), |d| d.car_name.clone());
    Ok(super::SplitSetup {
        cars: [first, car.to_owned()],
        customs: [false; 2],
        custom_ids: [None, None],
        devices: [crate::input::PlayerDevice::Keyboard, crate::input::PlayerDevice::KeyboardArrows],
        transmissions: [crate::settings::Transmission::Automatic; 2],
    })
}

/// `laps=3 opponents=2 difficulty=66 traffic=0` and `career`.
fn parse_options(args: &[&str]) -> Result<RaceOptions, String> {
    let mut options = RaceOptions::default();
    for arg in args {
        let (key, value) = arg.split_once('=').unwrap_or((arg, ""));
        let number = |name: &str| value.parse::<i32>().map_err(|_| format!("{name} needs a number, got {value:?}"));
        match key {
            "laps" => options.laps = Some(u32::try_from(number("laps")?).map_err(|_| "laps must be positive")?),
            "opponents" => {
                options.opponents =
                    Some(usize::try_from(number("opponents")?).map_err(|_| "opponents must be 0 or more")?)
            }
            "difficulty" => options.difficulty = Some(number("difficulty")?.clamp(0, 100)),
            "traffic" => options.traffic = Some(number("traffic")?.clamp(0, 100)),
            "heat" => {
                let level = u8::try_from(number("heat")?).ok().filter(|level| *level <= 3);
                options.heat = Some(level.ok_or("heat is 0 (none) to 3 (maximum)")?);
            }
            "time" => {
                let named = DayTime::ALL.into_iter().find(|time| time.label().eq_ignore_ascii_case(value));
                options.time = Some(named.ok_or_else(|| {
                    format!("time is one of: {}", DayTime::ALL.map(DayTime::label).join(", ").to_lowercase())
                })?);
            }
            "weather" => options.weather = Some(value.parse()?),
            "career" => options.career = true,
            "demo" => options.demo = true,
            _ => return Err(format!("unknown option {arg:?}; {USAGE}")),
        }
    }
    Ok(options)
}

fn list(scene: &WorldScene, filter: &str) -> Result<String, String> {
    let data = scene.gameplay.as_ref().ok_or("the race data could not be read from the install")?;
    let filter = filter.to_ascii_lowercase();
    let lines: Vec<String> = data
        .races
        .iter()
        .filter(|r| {
            let named = r.name.to_ascii_lowercase().contains(&filter) || race_event_id(r).starts_with(&filter);
            super::startable::can_start(r) && named
        })
        .map(|r| {
            let plural = |n: usize| if n == 1 { "" } else { "s" };
            // Where its marker is, as `tp` takes it.
            let marker = race_entry_sphere(data, r).map(|(at, _)| space::to_render(at.to_array()));
            let marker = marker.map(|at| format!(", marker at {:.0} {:.0}", at.x, at.y)).unwrap_or_default();
            format!(
                "{} {} ({}, {} lap{}, {} checkpoint{}{marker})",
                r.name,
                race_event_id(r),
                r.event_icon,
                r.laps,
                plural(r.laps.max(0) as usize),
                r.checkpoints.len(),
                plural(r.checkpoints.len())
            )
        })
        .collect();
    match lines.is_empty() {
        true => Err("no race matches".into()),
        false => Ok(format!("{} race(s)\n{}", lines.len(), lines.join("\n"))),
    }
}

impl WorldScene {
    /// One line about the race being run.
    pub(in crate::scenes::world) fn race_status(&self) -> String {
        let Some(session) = self.race.as_ref() else { return "no race is running".into() };
        let Some(engine) = session.engine.as_ref() else { return format!("{}: getting to the grid", session.name) };
        let places = engine.places();
        format!(
            "{}: {:?}, {:.1} s, place {}/{}, {} lap(s), phase {:?}",
            session.name,
            session.kind,
            engine.elapsed(),
            places[0],
            places.len(),
            engine.course().laps,
            engine.phase()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_parse_from_key_value_pairs() {
        let options = parse_options(&["laps=2", "opponents=1", "difficulty=250", "traffic=0", "career"]).unwrap();
        assert_eq!(options.laps, Some(2));
        assert_eq!(options.opponents, Some(1));
        assert_eq!(options.difficulty, Some(100), "clamped");
        assert_eq!(options.traffic, Some(0));
        assert!(options.career);
        assert!(parse_options(&["demo"]).unwrap().demo);
    }

    #[test]
    fn heat_is_a_level_from_none_to_maximum() {
        assert_eq!(parse_options(&["heat=3"]).unwrap().heat, Some(3));
        assert_eq!(parse_options(&["heat=0"]).unwrap().heat, Some(0));
        assert!(parse_options(&["heat=4"]).is_err());
    }

    #[test]
    fn a_race_can_have_its_own_time_and_weather() {
        let options = parse_options(&["time=sunset", "weather=heavy_rain"]).unwrap();
        assert_eq!(
            (options.time, options.weather),
            (Some(DayTime::Sunset), Some(crate::settings::WeatherMode::HeavyRain))
        );
        assert!(parse_options(&["time=late"]).is_err());
        assert!(parse_options(&["weather=snow"]).is_err());
    }

    #[test]
    fn a_bad_option_is_an_error() {
        assert!(parse_options(&["laps=x"]).is_err());
        assert!(parse_options(&["laps=-1"]).is_err());
        assert!(parse_options(&["speed=3"]).is_err());
    }
}

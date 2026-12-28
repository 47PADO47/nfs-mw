//! A picture as one line of text: the camera, the car, where it stands, and the time and the weather. The line is drawn on screen
//! (`overlay.rs`) so that a screenshot carries what is needed to take it again: `shot <the line>` in the console puts it all back.

use super::prefs::ShotFields;
use crate::viewer::camera::pose::Pose;
use crate::viewer::{Scene, SunMode};

pub(crate) const USAGE: &str =
    "shot [cam=x,y,z,heading,pitch,fov] [car=NAME] [at=x,y,heading] [time=0-24] [clouds=0-1] [rain=0-1] [wet=0-1]";

/// Rain weaker than this is none.
const DRY: f32 = 0.02;

/// What a picture was taken with. A part that is `None` was not known, or is left as it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Shot {
    /// x, y, z, heading, pitch (degrees) and the vertical field of view.
    pub cam: Option<[f32; 6]>,
    pub car: Option<String>,
    /// Where the car stands (x, y) and its heading in degrees.
    pub at: Option<[f32; 3]>,
    pub time: Option<f32>,
    pub clouds: Option<f32>,
    pub rain: Option<f32>,
    pub wet: Option<f32>,
    /// The district and the speed in km/h: said, never put back.
    pub section: Option<String>,
    pub speed: Option<f32>,
}

impl Shot {
    /// What the scene shows now.
    pub(crate) fn of(scene: &mut dyn Scene) -> Self {
        let view = scene.extra_options().and_then(|state| state.view);
        let cam = view.and_then(|view| Some([view.eye.x, view.eye.y, view.eye.z, view.heading, view.pitch, view.fov?]));
        let player = scene.player_car();
        let car = scene.garage().map(|model| model.worn.as_ref().unwrap_or(&model.applied).car.clone());
        let environment = scene.environment();
        Self {
            cam,
            car: car.filter(|car| !car.is_empty()),
            at: player.map(|car| [car.position[0], car.position[1], car.heading.to_degrees().rem_euclid(360.0)]),
            time: environment.filter(|e| e.sun_mode == SunMode::CustomClock).map(|e| e.hour),
            clouds: environment.map(|e| e.cloud_intensity),
            rain: environment.map(|e| e.rain_intensity),
            wet: environment.map(|e| e.road_wetness),
            section: scene.world_info().and_then(|world| world.section),
            speed: player.map(|car| car.speed.abs() * 3.6),
        }
    }

    /// Only the parts `fields` asks for.
    pub(crate) fn only(mut self, fields: ShotFields) -> Self {
        if !fields.camera {
            self.cam = None;
        }
        if !fields.car {
            self.car = None;
        }
        if !fields.place {
            self.at = None;
        }
        if !fields.weather {
            (self.time, self.clouds, self.rain, self.wet) = (None, None, None, None);
        }
        if !fields.extras {
            (self.section, self.speed) = (None, None);
        }
        self
    }

    /// The line `shot` takes back.
    pub(crate) fn line(&self) -> String {
        let mut words = vec!["shot".to_owned()];
        if let Some(cam) = self.cam {
            words.push(format!("cam={}", numbers(&cam)));
        }
        if let Some(car) = &self.car {
            words.push(format!("car={car}"));
        }
        if let Some(at) = self.at {
            words.push(format!("at={}", numbers(&at)));
        }
        for (name, value) in [("time", self.time), ("clouds", self.clouds), ("rain", self.rain), ("wet", self.wet)] {
            if let Some(value) = value {
                words.push(format!("{name}={value:.2}"));
            }
        }
        words.join(" ")
    }

    /// The parts that are only to read.
    pub(crate) fn extras(&self) -> String {
        let speed = self.speed.map(|speed| format!("{speed:.0} km/h"));
        self.section.iter().cloned().chain(speed).collect::<Vec<_>>().join("  ")
    }

    pub(crate) fn parse(args: &[&str]) -> Result<Self, String> {
        let mut shot = Self::default();
        for word in args.iter().filter(|word| **word != "shot") {
            let (name, value) = word.split_once('=').ok_or_else(|| format!("{word:?} has no = (usage: {USAGE})"))?;
            match name {
                "cam" => shot.cam = Some(read(name, value)?),
                "at" => shot.at = Some(read(name, value)?),
                "car" => shot.car = Some(value.to_owned()),
                "time" => shot.time = Some(within(name, value, 0.0..=24.0)?),
                "clouds" => shot.clouds = Some(within(name, value, 0.0..=1.0)?),
                "rain" => shot.rain = Some(within(name, value, 0.0..=1.0)?),
                "wet" => shot.wet = Some(within(name, value, 0.0..=1.0)?),
                _ => return Err(format!("{name:?} is not part of a shot (usage: {USAGE})")),
            }
        }
        Ok(shot)
    }

    /// The console lines that put the picture back, in the order that works: the car first, then its place, which both wait for
    /// the world to load, and the camera last. `driven` is the car that is driven now.
    pub(crate) fn commands(&self, driven: Option<&str>) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(car) = self.car.as_ref().filter(|car| driven.is_none_or(|now| !now.eq_ignore_ascii_case(car))) {
            lines.push(format!("drive {car}"));
            lines.push("wait ready".into());
        }
        if let Some([x, y, heading]) = self.at {
            lines.push(format!("tp {x} {y} {heading}"));
            lines.push("wait ready".into());
        }
        if let Some(hour) = self.time {
            lines.push(format!("environment hour {hour}"));
        }
        if let Some(clouds) = self.clouds {
            lines.push(format!("environment clouds {clouds}"));
        }
        if let Some(rain) = self.rain {
            let rain = match rain < DRY {
                true => "0".to_owned(),
                false => rain.to_string(),
            };
            lines.push(format!("environment rain {rain}"));
        }
        if let Some(wet) = self.wet {
            lines.push(format!("environment wet {wet}"));
        }
        if let Some([x, y, z, heading, pitch, fov]) = self.cam {
            lines.push(format!("cam {x} {y} {z} {heading} {pitch} {fov}"));
        }
        lines
    }
}

/// Two decimals each: a hundredth of a degree is less than a pixel of a 4K picture.
fn numbers(values: &[f32]) -> String {
    let tidy = |value: &f32| match (value * 100.0).round() == 0.0 {
        true => 0.0,
        false => *value,
    };
    values.iter().map(|value| format!("{:.2}", tidy(value))).collect::<Vec<_>>().join(",")
}

fn read<const N: usize>(name: &str, text: &str) -> Result<[f32; N], String> {
    let values: Vec<f32> = text.split(',').map_while(|value| value.trim().parse().ok()).collect();
    let values = values.into_iter().filter(|value: &f32| value.is_finite()).collect::<Vec<_>>();
    values.try_into().map_err(|_| format!("{name} takes {N} numbers with commas between them (usage: {USAGE})"))
}

fn within(name: &str, text: &str, range: std::ops::RangeInclusive<f32>) -> Result<f32, String> {
    let value = text.parse().ok().filter(|value| range.contains(value));
    value.ok_or_else(|| format!("{name} is a number from {} to {}", range.start(), range.end()))
}

/// Whether the camera part is one the `cam` command takes.
pub(crate) fn check(shot: &Shot) -> Result<(), String> {
    let Some(cam) = shot.cam else { return Ok(()) };
    let words: Vec<String> = cam.iter().map(f32::to_string).collect();
    Pose::parse(&words.iter().map(String::as_str).collect::<Vec<_>>()).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot() -> Shot {
        Shot {
            cam: Some([2314.5, -871.25, 48.125, 181.5, -4.25, 60.0]),
            car: Some("BMWM3GTR".into()),
            at: Some([2310.0, -870.0, 92.5]),
            time: Some(18.5),
            clouds: Some(0.3),
            rain: Some(0.0),
            wet: Some(0.55),
            ..Default::default()
        }
    }

    #[test]
    fn a_line_read_back_is_the_same_shot() {
        let line = shot().line();
        assert_eq!(
            line,
            "shot cam=2314.50,-871.25,48.12,181.50,-4.25,60.00 car=BMWM3GTR at=2310.00,-870.00,92.50 time=18.50 clouds=0.30 rain=0.00 wet=0.55"
        );
        let words: Vec<&str> = line.split_whitespace().collect();
        assert_eq!(Shot::parse(&words).unwrap().line(), line);
    }

    #[test]
    fn the_camera_is_set_last_and_the_driven_car_is_kept() {
        let lines = shot().commands(Some("bmwm3gtr"));
        assert_eq!(lines[0], "tp 2310 -870 92.5");
        assert_eq!(lines.last().unwrap(), "cam 2314.5 -871.25 48.125 181.5 -4.25 60");
        assert_eq!(shot().commands(None)[0], "drive BMWM3GTR");
        assert!(lines.contains(&"environment rain 0".to_owned()));
    }

    #[test]
    fn a_shot_says_what_is_wrong_with_it() {
        assert!(Shot::parse(&["cam=1,2,3"]).unwrap_err().contains("takes 6 numbers"));
        assert!(Shot::parse(&["time=99"]).unwrap_err().contains("0 to 24"));
        assert!(Shot::parse(&["sun=1"]).unwrap_err().contains("not part of a shot"));
        assert!(Shot::parse(&["hello"]).is_err());
        let steep = Shot { cam: Some([0.0, 0.0, 0.0, 0.0, 95.0, 60.0]), ..Default::default() };
        assert!(check(&steep).is_err() && check(&shot()).is_ok());
    }

    #[test]
    fn only_the_chosen_parts_are_said() {
        let fields = ShotFields { car: false, place: false, weather: false, ..Default::default() };
        assert_eq!(shot().only(fields).line(), "shot cam=2314.50,-871.25,48.12,181.50,-4.25,60.00");
    }
}

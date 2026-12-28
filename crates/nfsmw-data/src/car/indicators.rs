//! Where a car's indicators are, as the car states it: `CARS/<CAR>/INDICATORS.TOML` beside its model
//! (docs/modding/car-lamps.md#indicators), or the built-in table for the game's own traffic.
//!
//! A place is a box round the lens in the car model's frame: +x forward, +y left, +z up, metres.

use anyhow::{Result, ensure};
use game_install::{GameDir, Provider};
use serde::Deserialize;

const FILE: &str = "INDICATORS.TOML";
const MOST_LAMPS: usize = 12;
/// The farthest a lens may be from the origin of the car, and the largest box, metres.
const FARTHEST: f32 = 15.0;
const LARGEST: f32 = 1.0;

/// The way a lamp shines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum End {
    Front,
    Rear,
    /// A repeater on the wing or the door.
    Side,
}

/// The light of a lamp. American cars of the time signal with their red brake lamps.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Colour {
    #[default]
    Amber,
    Red,
}

/// The paint in the box that is the lens; the rest of the box stays dark.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Paint {
    #[default]
    Any,
    Amber,
    Red,
    Clear,
}

/// The outline of the lens in its box.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    #[default]
    Box,
    /// The ellipse that fills the box, seen from where the lamp shines.
    Round,
}

/// One lens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub left: bool,
    pub end: End,
    pub at: [f32; 3],
    pub size: [f32; 3],
    pub colour: Colour,
    pub paint: Paint,
    pub shape: Shape,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Side {
    /// `at` is the left lamp, and the right one is its mirror image.
    #[default]
    Both,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lamp {
    #[serde(default)]
    side: Side,
    end: End,
    at: [f32; 3],
    size: [f32; 3],
    #[serde(default)]
    colour: Colour,
    #[serde(default)]
    paint: Paint,
    #[serde(default)]
    shape: Shape,
}

impl Lamp {
    fn check(&self) -> Result<()> {
        ensure!(self.at.iter().all(|v| v.abs() <= FARTHEST), "a lamp at {:?} is not on the car", self.at);
        ensure!(self.size.iter().all(|v| *v > 0.0 && *v <= LARGEST), "a lamp of {:?} m", self.size);
        ensure!(self.side != Side::Both || self.at[1] > 0.0, "a mirrored lamp is given on the left (y above 0)");
        Ok(())
    }

    fn places(self) -> impl Iterator<Item = Place> {
        let place = |left: bool, y: f32| Place {
            left,
            end: self.end,
            at: [self.at[0], y, self.at[2]],
            size: self.size,
            colour: self.colour,
            paint: self.paint,
            shape: self.shape,
        };
        let y = self.at[1];
        let pair = match self.side {
            Side::Both => [Some(place(true, y)), Some(place(false, -y))],
            Side::Left => [Some(place(true, y)), None],
            Side::Right => [None, Some(place(false, y))],
        };
        pair.into_iter().flatten()
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stated {
    #[serde(default)]
    lamp: Vec<Lamp>,
}

impl Stated {
    fn places(self) -> Result<Vec<Place>> {
        ensure!(self.lamp.len() <= MOST_LAMPS, "{} lamps, the most is {MOST_LAMPS}", self.lamp.len());
        self.lamp.iter().try_for_each(Lamp::check)?;
        Ok(self.lamp.into_iter().flat_map(Lamp::places).collect())
    }
}

/// The places in the text of an `INDICATORS.TOML`. One without a lamp says that the car has none.
pub fn parse(text: &str) -> Result<Vec<Place>> {
    toml::from_str::<Stated>(text)?.places()
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StockCar {
    names: Vec<String>,
    #[serde(default)]
    lamp: Vec<Lamp>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StockCars {
    car: Vec<StockCar>,
}

fn stock(car: &str) -> Option<Vec<Place>> {
    let table: StockCars = toml::from_str(include_str!("indicators/stock.toml")).expect("the built-in table is valid");
    let own = table.car.into_iter().find(|entry| entry.names.iter().any(|name| name.eq_ignore_ascii_case(car)))?;
    Stated { lamp: own.lamp }.places().ok()
}

/// The indicators `car` states. `None` when neither a file nor the built-in table knows its model.
pub(super) fn read(dir: &GameDir, car: &str) -> Option<Vec<Place>> {
    let model = dir.provider(&format!("CARS/{car}/GEOMETRY.BIN"))?;
    let file = format!("CARS/{car}/{FILE}");
    // The places belong to a model, so a file of another mod than the one that brings the model says nothing.
    if dir.provider(&file) == Some(model) {
        let read = || parse(std::str::from_utf8(&dir.read(&file)?)?);
        match read() {
            Ok(places) => return Some(places),
            Err(error) => log::warn!("{file}: {error:#}"),
        }
    }
    (model == Provider::Install).then(|| stock(car)).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lamp_is_mirrored_unless_it_names_its_side() {
        let places = parse(
            r#"
            [[lamp]]
            end = "front"
            at = [2.1, 0.7, 0.6]
            size = [0.2, 0.2, 0.1]

            [[lamp]]
            end = "side"
            side = "right"
            at = [1.1, -0.8, 0.7]
            size = [0.1, 0.1, 0.1]
            colour = "red"
            paint = "clear"
            shape = "round"
            "#,
        )
        .unwrap();
        let ends: Vec<_> = places.iter().map(|p| (p.left, p.end, p.at[1])).collect();
        assert_eq!(ends, [(true, End::Front, 0.7), (false, End::Front, -0.7), (false, End::Side, -0.8)]);
        assert_eq!((places[0].colour, places[0].paint), (Colour::Amber, Paint::Any));
        assert_eq!((places[0].shape, places[2].shape), (Shape::Box, Shape::Round));
        assert_eq!((places[2].colour, places[2].paint), (Colour::Red, Paint::Clear));
    }

    #[test]
    fn a_file_without_lamps_says_there_are_none_and_a_wrong_one_is_refused() {
        assert_eq!(parse("").unwrap(), []);
        let lamp = |at: &str, size: &str| parse(&format!("[[lamp]]\nend = \"rear\"\nat = {at}\nsize = {size}\n"));
        assert!(lamp("[-2.0, 0.6, 0.7]", "[0.1, 0.1, 0.1]").is_ok());
        assert!(lamp("[-2.0, -0.6, 0.7]", "[0.1, 0.1, 0.1]").is_err(), "a mirrored lamp starts on the left");
        assert!(lamp("[-2.0, 0.6, 0.7]", "[0.1, 0.0, 0.1]").is_err());
        assert!(lamp("[-2.0, 0.6, 0.7]", "[0.1, nan, 0.1]").is_err());
        assert!(lamp("[-90.0, 0.6, 0.7]", "[0.1, 0.1, 0.1]").is_err());
        assert!(parse("[[lamp]]\nend = \"top\"").is_err());
    }

    #[test]
    fn the_built_in_table_is_valid() {
        let table: StockCars = toml::from_str(include_str!("indicators/stock.toml")).unwrap();
        for car in table.car {
            let names = car.names.clone();
            let places = Stated { lamp: car.lamp }.places().unwrap();
            assert!(!names.is_empty() && !places.is_empty(), "{names:?}");
        }
        assert_eq!(stock("no such car"), None);
    }
}

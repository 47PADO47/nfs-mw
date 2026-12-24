//! The settings of the street-race flame. It shares none with the jet: they mean something else there.
use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use super::exhaust_style::{ExhaustStyle, FlameKind};

/// Its table in the file, which also holds the choice between the two flames. Versions without this flame refuse a whole
/// `exhaust_style` with a field they do not know, but keep a table they do not know as it is.
const TABLE: &str = "street_flame";
/// The table of the first test builds. They took length, brightness and the like from the jet's own.
const EARLY: &str = "fireball_exhaust";

/// Percentages of the usual look, and the three colours the gas goes through.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StreetFlame {
    /// The stream as it leaves the pipe,
    pub root: [u8; 3],
    /// the fire it bursts into,
    pub body: [u8; 3],
    /// and the last wisps that tear off.
    pub tips: [u8; 3],
    pub length: u16,
    pub width: u16,
    pub brightness: u16,
    /// How white-hot the inside burns.
    pub core: u16,
    /// Light thrown on the car and the road.
    pub glow: u16,
    pub sparks: u16,
    pub smoke: u16,
    pub speed: u16,
    /// How torn its outline is.
    pub ragged: u16,
    /// How unevenly it burns.
    pub sputter: u16,
    /// How much bigger it is as it lights.
    pub blast: u16,
    /// How far its end climbs.
    pub rise: u16,
    /// How much the passing air and turns bend it.
    pub wind: u16,
    /// How much all of this varies with the burn, the engine, the speed and the bottle.
    pub dynamic: u16,
}

impl Default for StreetFlame {
    fn default() -> Self {
        Self {
            root: [50, 105, 255],
            body: [255, 214, 114],
            tips: [255, 124, 22],
            length: 100,
            width: 100,
            brightness: 100,
            core: 100,
            glow: 100,
            sparks: 100,
            smoke: 100,
            speed: 100,
            ragged: 100,
            sputter: 100,
            blast: 100,
            rise: 100,
            wind: 100,
            dynamic: 100,
        }
    }
}

impl StreetFlame {
    /// Size and brightness end where there still is a flame, speed where it still moves like one.
    pub const SIZE: RangeInclusive<u16> = 40..=200;
    pub const BRIGHTNESS: RangeInclusive<u16> = 20..=200;
    pub const SPEED: RangeInclusive<u16> = 50..=200;
    pub const AMOUNT: RangeInclusive<u16> = 0..=200;

    /// Named sets of colours: pipe, fire and tips.
    pub const COLOURS: [(&str, [[u8; 3]; 3]); 6] = [
        ("Street race", [[50, 105, 255], [255, 214, 114], [255, 124, 22]]),
        ("Purple haze", [[70, 120, 255], [255, 88, 190], [255, 50, 150]]),
        ("Hot pink", [[255, 120, 215], [255, 42, 112], [220, 16, 70]]),
        ("Ice blue", [[70, 150, 255], [84, 128, 255], [44, 56, 235]]),
        ("Inferno", [[90, 130, 255], [255, 128, 34], [235, 44, 8]]),
        ("Toxic", [[150, 80, 255], [70, 255, 90], [24, 190, 60]]),
    ];

    pub fn colours(&self) -> [[u8; 3]; 3] {
        [self.root, self.body, self.tips]
    }

    pub fn set_colours(&mut self, colours: [[u8; 3]; 3]) {
        [self.root, self.body, self.tips] = colours;
    }

    /// Every percentage inside its range: a value typed into the file does not cost the rest of the table.
    fn clamped(mut self) -> Self {
        let clamp = |value: &mut u16, range: RangeInclusive<u16>| *value = (*value).clamp(*range.start(), *range.end());
        clamp(&mut self.length, Self::SIZE);
        clamp(&mut self.width, Self::SIZE);
        clamp(&mut self.brightness, Self::BRIGHTNESS);
        clamp(&mut self.speed, Self::SPEED);
        for value in [
            &mut self.core,
            &mut self.glow,
            &mut self.sparks,
            &mut self.smoke,
            &mut self.ragged,
            &mut self.sputter,
            &mut self.blast,
            &mut self.rise,
            &mut self.wind,
            &mut self.dynamic,
        ] {
            clamp(value, Self::AMOUNT);
        }
        self
    }
}

#[derive(Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    kind: FlameKind,
    #[serde(flatten)]
    flame: StreetFlame,
}

pub(super) fn write(style: &ExhaustStyle, table: &mut Table) -> anyhow::Result<()> {
    let stored = Stored { kind: style.kind, flame: style.street };
    table.insert(TABLE.to_owned(), Value::try_from(stored)?);
    Ok(())
}

/// Adds the choice of flame and the flame's own settings to the `jet` of the file.
pub(super) fn read(table: &Table, jet: Option<ExhaustStyle>) -> Option<ExhaustStyle> {
    if let Some(value) = table.get(TABLE) {
        return match value.clone().try_into::<Stored>() {
            Ok(Stored { kind, flame }) => {
                Some(ExhaustStyle { kind, street: flame.clamped(), ..jet.unwrap_or_default() })
            }
            Err(error) => {
                log::warn!("ignoring {TABLE}: {error}");
                jet
            }
        };
    }
    match table.get(EARLY).cloned().map(Value::try_into::<Early>) {
        Some(Ok(early)) => Some(early.moved(jet.unwrap_or_default())),
        _ => jet,
    }
}

#[derive(Deserialize)]
#[serde(default)]
struct Early {
    kind: FlameKind,
    core: u16,
    blast: u16,
    pulse: u16,
    glow: u16,
    sparks: u16,
    smoke: u16,
}

impl Default for Early {
    fn default() -> Self {
        Self { kind: FlameKind::Jet, core: 100, blast: 100, pulse: 100, glow: 100, sparks: 100, smoke: 100 }
    }
}

impl Early {
    /// What the two flames shared goes to the one that was burning, where it still means the same. The jet was tuned by
    /// accident then, so it gets its usual values back.
    fn moved(self, shared: ExhaustStyle) -> ExhaustStyle {
        let usual = ExhaustStyle::default();
        let of = |value: u16, usual: u16| (f32::from(value) * 100.0 / f32::from(usual)).round() as u16;
        let own = StreetFlame {
            core: self.core,
            blast: self.blast,
            sputter: self.pulse,
            glow: self.glow,
            sparks: self.sparks,
            smoke: self.smoke,
            ..Default::default()
        };
        if self.kind == FlameKind::Jet {
            return ExhaustStyle { street: own.clamped(), ..shared };
        }
        let street = StreetFlame {
            length: of(shared.length, usual.length),
            width: of(shared.width, usual.width),
            brightness: of(shared.brightness, usual.brightness),
            speed: of(shared.flow, usual.flow),
            ragged: of(shared.turbulence, usual.turbulence),
            wind: of(shared.response, usual.response),
            ..own
        };
        ExhaustStyle { kind: self.kind, street: street.clamped(), ..usual }
    }
}

#[cfg(test)]
mod tests {
    use super::super::exhaust_style::parse;
    use super::*;

    #[test]
    fn versions_without_the_flame_keep_reading_the_jet() {
        let street = StreetFlame { glow: 150, length: 70, tips: [1, 2, 3], ..Default::default() };
        let style = ExhaustStyle { kind: FlameKind::Fireball, length: 90, street, ..Default::default() };
        let mut table = Table::new();
        style.write(&mut table).unwrap();
        let shared = table["exhaust_style"].as_table().unwrap();
        assert_eq!(shared.len(), 8, "they refuse unknown fields: {shared:?}");
        assert_eq!(parse(&table), Some(style));
        // Such a version writes the jet and leaves the other table alone.
        table["exhaust_style"].as_table_mut().unwrap().insert("length".into(), Value::Integer(60));
        assert_eq!(parse(&table), Some(ExhaustStyle { length: 60, ..style }));
        table.remove("exhaust_style");
        assert_eq!(parse(&table), Some(ExhaustStyle { length: 130, ..style }));
        assert_eq!(parse(&Table::new()), None);
    }

    #[test]
    fn the_early_table_moves_over_once_and_the_jet_gets_its_own_values_back() {
        let text = "[exhaust_style]\nlength = 130\nflow = 59\nturbulence = 97\ncurl = 180\n\
                    [fireball_exhaust]\nkind = \"fireball\"\npulse = 131\nsparks = 40";
        let mut table: Table = text.parse().unwrap();
        let moved = parse(&table).unwrap();
        let street = StreetFlame { speed: 50, sputter: 131, sparks: 40, ..Default::default() };
        assert_eq!(moved, ExhaustStyle { kind: FlameKind::Fireball, street, ..Default::default() });
        // The early table stays for the early builds, but is not looked at again.
        let changed = ExhaustStyle { length: 90, ..moved };
        changed.write(&mut table).unwrap();
        assert!(table.contains_key(EARLY));
        assert_eq!(parse(&table), Some(changed));
        let jet: Table = "[exhaust_style]\nlength = 90\n[fireball_exhaust]\nglow = 50".parse().unwrap();
        let kept = parse(&jet).unwrap();
        assert_eq!((kept.length, kept.street.length, kept.street.glow), (90, 100, 50), "a tuned jet stays tuned");
    }

    #[test]
    fn a_bad_value_does_not_take_the_rest_with_it() {
        let table = "[exhaust_style]\nlength = 90\n[street_flame]\nspeed = 0\nglow = 900\nwidth = 120".parse().unwrap();
        let street = StreetFlame { speed: 50, glow: 200, width: 120, ..Default::default() };
        assert_eq!(parse(&table), Some(ExhaustStyle { length: 90, street, ..Default::default() }));
        let broken = "[exhaust_style]\nlength = 90\n[street_flame]\nspeed = \"fast\"".parse().unwrap();
        assert_eq!(parse(&broken), Some(ExhaustStyle { length: 90, ..Default::default() }));
    }

    #[test]
    fn the_usual_colours_are_a_named_set() {
        assert_eq!(StreetFlame::default().colours(), StreetFlame::COLOURS[0].1);
    }
}

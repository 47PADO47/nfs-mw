//! Shared cosmetic flame shape; colour overrides of the jet remain in the car preset.
use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use super::street_flame::{self, StreetFlame};

/// Which nitrous flame burns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlameKind {
    /// A thin, straight jet.
    #[default]
    Jet,
    /// Gas that streams out, flares and tears apart.
    Fireball,
}

/// The jet's percentages, and beside them the other flame with its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExhaustStyle {
    pub length: u16,
    pub width: u16,
    pub brightness: u16,
    pub density: u16,
    pub flow: u16,
    pub turbulence: u16,
    pub curl: u16,
    pub response: u16,
    #[serde(skip)]
    pub kind: FlameKind,
    #[serde(skip)]
    pub street: StreetFlame,
}

impl Default for ExhaustStyle {
    fn default() -> Self {
        Self {
            length: 130,
            width: 100,
            brightness: 135,
            density: 100,
            flow: 118,
            turbulence: 97,
            curl: 100,
            response: 115,
            kind: FlameKind::Jet,
            street: StreetFlame::default(),
        }
    }
}

impl ExhaustStyle {
    pub(super) fn write(&self, table: &mut Table) -> anyhow::Result<()> {
        self.validate()?;
        table.insert("exhaust_style".to_owned(), Value::try_from(self)?);
        street_flame::write(self, table)
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        for (name, value, min, max) in [
            ("length", self.length, 0, 200),
            ("width", self.width, 0, 200),
            ("brightness", self.brightness, 0, 200),
            ("density", self.density, 0, 200),
            ("flow", self.flow, 0, 200),
            ("turbulence", self.turbulence, 0, 200),
            ("curl", self.curl, 0, 200),
            ("motion response", self.response, 0, 200),
        ] {
            anyhow::ensure!((min..=max).contains(&value), "Exhaust {name} is outside {min}..={max}%");
        }
        Ok(())
    }
}

pub(super) fn parse(table: &Table) -> Option<ExhaustStyle> {
    let jet = table.get("exhaust_style").and_then(|value| {
        let result = value.clone().try_into::<ExhaustStyle>().map_err(anyhow::Error::from).and_then(|style| {
            style.validate()?;
            Ok(style)
        });
        result.inspect_err(|error| log::warn!("ignoring exhaust_style: {error}")).ok()
    });
    street_flame::read(table, jet)
}

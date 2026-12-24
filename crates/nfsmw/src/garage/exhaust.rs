//! Local enhanced-exhaust appearance, stored with an F6 car preset.
use crate::settings::{FlameKind, StreetFlame};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExhaustSelection {
    pub root: [u8; 3],
    pub tail: [u8; 3],
    #[serde(skip_serializing)]
    pub length: u16,
    #[serde(skip_serializing)]
    pub width: u16,
    #[serde(skip_serializing)]
    pub brightness: u16,
    #[serde(skip_serializing)]
    pub density: u16,
    #[serde(skip_serializing)]
    pub flow: u16,
    #[serde(skip_serializing)]
    pub turbulence: u16,
    #[serde(skip_serializing)]
    pub curl: u16,
    #[serde(skip_serializing)]
    pub response: u16,
    /// Shared by every car and kept with the settings, like the percentages above.
    #[serde(skip)]
    pub kind: FlameKind,
    #[serde(skip)]
    pub street: StreetFlame,
}

impl Default for ExhaustSelection {
    fn default() -> Self {
        let style = crate::settings::ExhaustStyle::default();
        Self {
            root: [90, 200, 255],
            tail: [247, 228, 172],
            kind: style.kind,
            street: style.street,
            length: style.length,
            width: style.width,
            brightness: style.brightness,
            density: style.density,
            flow: style.flow,
            turbulence: style.turbulence,
            curl: style.curl,
            response: style.response,
        }
    }
}

impl ExhaustSelection {
    /// Resolve release-relative percentages to the flame's original authoring units.
    /// A value of 100 reproduces the approved release appearance for each control.
    pub fn authored(&self) -> Self {
        let scale = |value: u16, baseline: u16| (f32::from(value) * f32::from(baseline) / 100.0).round() as u16;
        Self {
            length: scale(self.length, 64),
            width: scale(self.width, 62),
            brightness: scale(self.brightness, 150),
            density: scale(self.density, 137),
            flow: scale(self.flow, 155),
            turbulence: scale(self.turbulence, 45),
            curl: scale(self.curl, 27),
            response: scale(self.response, 200),
            ..self.clone()
        }
    }

    pub fn style(&self) -> crate::settings::ExhaustStyle {
        crate::settings::ExhaustStyle {
            kind: self.kind,
            street: self.street,
            length: self.length,
            width: self.width,
            brightness: self.brightness,
            density: self.density,
            flow: self.flow,
            turbulence: self.turbulence,
            curl: self.curl,
            response: self.response,
        }
    }

    pub fn set_style(&mut self, style: crate::settings::ExhaustStyle) {
        self.kind = style.kind;
        self.street = style.street;
        self.length = style.length;
        self.width = style.width;
        self.brightness = style.brightness;
        self.density = style.density;
        self.flow = style.flow;
        self.turbulence = style.turbulence;
        self.curl = style.curl;
        self.response = style.response;
    }
    pub fn validate(&self) -> anyhow::Result<()> {
        self.style().validate()
    }

    pub fn compact() -> Self {
        Self { length: 86, width: 97, brightness: 93, ..Self::default() }
    }

    pub fn aggressive() -> Self {
        Self { length: 156, width: 137, brightness: 117, density: 102, flow: 103, turbulence: 111, ..Self::default() }
    }

    /// The other flame, with its usual settings.
    #[cfg(test)]
    pub fn street() -> Self {
        Self { kind: FlameKind::Fireball, ..Self::default() }
    }
}

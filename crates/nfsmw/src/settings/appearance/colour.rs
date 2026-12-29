//! The colour look (docs/colour-looks.md): one list for the colours of the whole picture. It grew out of the visual
//! treatment, which still says so for its own two looks and for none: `visual_treatment` with `treatment_strength`. The
//! modern looks are saved beside those, so an older build that shares the profile keeps the picture it had.

use blackbox_gfx::{ColourTreatmentOverride, PictureGrade, PictureLook};
use serde::{Deserialize, Serialize};

use crate::settings::{Settings, VisualTreatment};

/// How much of the reference treatment the subtle look starts with. Players who like it sit between a fifth and a half.
const SUBTLE: f32 = 0.34;

/// The original look cuts off at white, as the original does, at its full strength. Below this share of it the highlights
/// roll off softly and the shadows keep their detail; in between the one goes over into the other.
const SOFT_BELOW: f32 = 0.9;

/// Which colours the picture has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// The treatment of the original.
    Original,
    /// A share of the treatment of the reference mod.
    Subtle,
    /// The scene as it is lit, without a treatment.
    Untouched,
    Natural,
    Modern,
    Film,
}

impl Look {
    /// In the order for comparing them: from the original to further away from it.
    pub const ALL: [Self; 6] = [Self::Original, Self::Subtle, Self::Untouched, Self::Natural, Self::Modern, Self::Film];
}

names!(
    Look,
    "original, subtle, untouched, natural, modern or film",
    [
        (Self::Original, "original"),
        (Self::Subtle, "subtle"),
        (Self::Untouched, "untouched"),
        (Self::Natural, "natural"),
        (Self::Modern, "modern"),
        (Self::Film, "film"),
    ]
);

/// A look that takes the place of the treatment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NewLook {
    #[default]
    None,
    Natural,
    Modern,
    Film,
}

/// What is saved beside the treatment. Each look keeps its own strength, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Colour {
    pub modern_look: NewLook,
    /// The strength of the original look while another one is on.
    pub original: f32,
    /// The strength of the subtle look while another one is on.
    pub subtle: f32,
    pub natural: f32,
    pub modern: f32,
    pub film: f32,
    pub brighter_nights: bool,
}

impl Default for Colour {
    fn default() -> Self {
        let full = 1.0;
        Self {
            modern_look: NewLook::None,
            original: full,
            subtle: SUBTLE,
            natural: full,
            modern: full,
            film: full,
            brighter_nights: false,
        }
    }
}

/// What the colour steps of the renderer are asked for.
pub(in crate::settings) struct Steps {
    pub treatment: f32,
    pub roll_off: f32,
    pub replacement: Option<ColourTreatmentOverride>,
    pub picture: PictureGrade,
}

impl Colour {
    fn kept(&mut self, look: Look) -> Option<&mut f32> {
        match look {
            Look::Untouched => None,
            Look::Original => Some(&mut self.original),
            Look::Subtle => Some(&mut self.subtle),
            Look::Natural => Some(&mut self.natural),
            Look::Modern => Some(&mut self.modern),
            Look::Film => Some(&mut self.film),
        }
    }

    pub(super) fn sanitized(self) -> Self {
        let usual = Self::default();
        let pick = |value: f32, usual: f32| match value.is_finite() {
            true => value.clamp(0.0, 1.0),
            false => usual,
        };
        Self {
            original: pick(self.original, usual.original),
            subtle: pick(self.subtle, usual.subtle),
            natural: pick(self.natural, usual.natural),
            modern: pick(self.modern, usual.modern),
            film: pick(self.film, usual.film),
            ..self
        }
    }
}

impl Settings {
    /// The look the picture has now, whichever settings brought it about.
    pub fn colour_look(&self) -> Look {
        match (self.appearance.colour.modern_look, self.visual_treatment) {
            (NewLook::Natural, _) => Look::Natural,
            (NewLook::Modern, _) => Look::Modern,
            (NewLook::Film, _) => Look::Film,
            (NewLook::None, VisualTreatment::Off) => Look::Untouched,
            (NewLook::None, VisualTreatment::Low | VisualTreatment::High) => Look::Original,
            (NewLook::None, VisualTreatment::Reference) => Look::Subtle,
        }
    }

    /// Put on `look` with the strength it had last.
    pub fn select_colour_look(&mut self, look: Look) {
        let now = self.colour_look();
        if now == look {
            return;
        }
        if let (Some(strength), Some(kept)) = (self.colour_strength(), self.appearance.colour.kept(now)) {
            *kept = strength;
        }
        self.appearance.colour.modern_look = match look {
            Look::Natural => NewLook::Natural,
            Look::Modern => NewLook::Modern,
            Look::Film => NewLook::Film,
            Look::Original | Look::Subtle | Look::Untouched => NewLook::None,
        };
        let treatment = match look {
            Look::Original => VisualTreatment::High,
            Look::Subtle => VisualTreatment::Reference,
            Look::Untouched => VisualTreatment::Off,
            Look::Natural | Look::Modern | Look::Film => return,
        };
        self.visual_treatment = treatment;
        self.appearance.treatment_strength = self.appearance.colour.kept(look).map(|strength| *strength);
    }

    /// The strength of the look, when it has one.
    pub fn colour_strength(&self) -> Option<f32> {
        let mut colour = self.appearance.colour.sanitized();
        match self.colour_look() {
            Look::Untouched => None,
            Look::Original | Look::Subtle => {
                let own = self.appearance.treatment_strength.unwrap_or_else(|| self.visual_treatment.strength());
                Some(own.clamp(0.0, 1.0))
            }
            look => colour.kept(look).map(|strength| *strength),
        }
    }

    /// Set the strength of the look. Nothing happens without a look that has one.
    pub fn set_colour_strength(&mut self, strength: f32) {
        let look = self.colour_look();
        let Some(kept) = self.appearance.colour.kept(look) else { return };
        *kept = strength;
        if matches!(look, Look::Original | Look::Subtle) {
            self.appearance.treatment_strength = Some(strength);
        }
    }

    pub(in crate::settings) fn colour_steps(&self) -> Steps {
        let brighter_nights = self.appearance.colour.brighter_nights;
        let look = match self.appearance.colour.modern_look {
            NewLook::None => {
                let own = self.appearance.treatment_strength.unwrap_or_else(|| self.visual_treatment.strength());
                let treatment = own.clamp(0.0, 1.0);
                return Steps {
                    treatment,
                    roll_off: match self.visual_treatment {
                        _ if treatment == 0.0 => 0.0,
                        VisualTreatment::Reference => 1.0,
                        _ => ((1.0 - treatment) / (1.0 - SOFT_BELOW)).min(1.0),
                    },
                    replacement: self.visual_treatment.parameter_override(),
                    picture: PictureGrade { brighter_nights, ..Default::default() },
                };
            }
            NewLook::Natural => PictureLook::Natural,
            NewLook::Modern => PictureLook::Modern,
            NewLook::Film => PictureLook::Film,
        };
        // A modern look has a tone curve of its own, so it takes the place of the treatment.
        let strength = self.colour_strength().unwrap_or_default();
        Steps {
            treatment: 0.0,
            roll_off: 0.0,
            replacement: None,
            picture: PictureGrade { look, strength, brighter_nights },
        }
    }
}

#[cfg(test)]
#[path = "colour_tests.rs"]
mod tests;

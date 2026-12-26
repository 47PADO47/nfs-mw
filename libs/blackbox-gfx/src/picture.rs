//! The look of the finished picture: one placed step of the post chain that turns the scene's light into the colours of
//! the display. Pure data; the pass itself belongs to the renderer.

/// The modern looks. Each is a grade and a tone curve of its own, made for a scene without a colour treatment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PictureLook {
    /// The scene as it is drawn, cut off at white.
    #[default]
    None,
    /// Neutral colours with soft highlights.
    Natural,
    /// More contrast and colour.
    Modern,
    /// Softer contrast, muted colours and warm highlights.
    Film,
}

/// What the picture step does. The default leaves the scene alone and is not in the chain.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PictureGrade {
    pub look: PictureLook,
    /// The share of the look, from 0 to 1.
    pub strength: f32,
    /// Lift the dark parts as the world turns to night. Works with and without a look; a day stays as it is.
    pub brighter_nights: bool,
}

impl PictureGrade {
    /// The strength clamped into 0..=1. A look without any strength is no look.
    pub fn sanitized(self) -> Self {
        let strength = match self.strength.is_finite() && self.look != PictureLook::None {
            true => self.strength.clamp(0.0, 1.0),
            false => 0.0,
        };
        let look = match strength > 0.0 {
            true => self.look,
            false => PictureLook::None,
        };
        Self { look, strength, ..self }
    }

    /// Whether the step draws anything.
    pub fn any(self) -> bool {
        self.brighter_nights || self.keeps_highlights()
    }

    /// Whether the scene has to keep what is brighter than white, for the tone curve of a look.
    pub fn keeps_highlights(self) -> bool {
        self.look != PictureLook::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_without_strength_is_no_look() {
        let grade = |look, strength| PictureGrade { look, strength, brighter_nights: false }.sanitized();
        assert_eq!(grade(PictureLook::Film, 0.0), PictureGrade::default());
        assert_eq!(grade(PictureLook::Film, f32::NAN), PictureGrade::default());
        assert_eq!(grade(PictureLook::None, 1.0), PictureGrade::default());
        assert_eq!(grade(PictureLook::Film, 3.0).strength, 1.0);
    }

    #[test]
    fn brighter_nights_need_no_look_and_no_highlights() {
        let nights = PictureGrade { brighter_nights: true, ..Default::default() };
        assert!(nights.any() && !nights.keeps_highlights());
        assert!(!PictureGrade::default().any());
    }
}

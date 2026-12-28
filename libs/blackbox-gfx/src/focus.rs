//! Scene-supplied screen effects, independent of user grading: the speedbreaker vignette, the speed and
//! pursuit radial blur, and a scene grade (a darkening tinted vignette, a colour multiplier and a contrast).

/// A grade of the finished frame: the edge of the screen goes towards `edge`, every colour is multiplied by `tint`, and
/// the contrast moves about mid grey. The scene mixes the values with its own level, so the neutral grade (the default)
/// leaves the frame as it is and draws no pass. A backend without the grade ignores it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenGrade {
    /// What the frame is multiplied by at the corners of the screen, per channel (1 leaves it).
    pub edge: [f32; 3],
    /// Where the edge starts to darken: the distance from the centre, 0 at the centre and 1 at a corner.
    pub inner: f32,
    /// What every colour is multiplied by, per channel.
    pub tint: [f32; 3],
    /// Contrast about mid grey: 1 leaves the frame, above 1 pushes it apart.
    pub contrast: f32,
}

impl Default for ScreenGrade {
    fn default() -> Self {
        Self { edge: [1.0; 3], inner: 0.5, tint: [1.0; 3], contrast: 1.0 }
    }
}

impl ScreenGrade {
    /// Whether the grade changes nothing (the `inner` distance does not matter then).
    pub fn is_neutral(&self) -> bool {
        self.edge == [1.0; 3] && self.tint == [1.0; 3] && self.contrast == 1.0
    }

    pub fn sanitized(self) -> Self {
        let pick = |v: f32, fallback: f32, max: f32| match v.is_finite() {
            true => v.clamp(0.0, max),
            false => fallback,
        };
        let colour = |c: [f32; 3]| [pick(c[0], 1.0, 4.0), pick(c[1], 1.0, 4.0), pick(c[2], 1.0, 4.0)];
        Self {
            edge: colour(self.edge),
            inner: pick(self.inner, 0.5, 1.0),
            tint: colour(self.tint),
            contrast: pick(self.contrast, 1.0, 4.0),
        }
    }
}

/// Axial distances in world units. The sharp interval is [near, far].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthOfField {
    pub near: f32,
    pub far: f32,
    /// The near plane used to draw the reverse-Z depth buffer.
    pub clip: f32,
}

/// The velocity motion blur of one frame: every pixel smeared along its own movement while a shutter is open. The
/// scene gives it anew each frame, since the times and the car change.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MotionBlur {
    /// How long the shutter is open, in seconds. It does not depend on the frame rate; 0 blurs nothing this frame.
    pub exposure: f32,
    /// The time between the last drawn frame and this one, in seconds.
    pub frame_time: f32,
    /// How much a turning camera blurs, 0 to 1. Travel always counts in full.
    pub camera_turns: f32,
    /// The car that stays sharp.
    pub car: Option<SharpCar>,
}

/// The box around the player's car. What moves along with it stays sharp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SharpCar {
    /// The box's own axes to the world.
    pub to_world: glam::Mat4,
    /// Half its size along those axes, metres.
    pub half: glam::Vec3,
}

impl MotionBlur {
    /// The values in their ranges; `None` when one of them is not a number.
    pub fn sanitized(self) -> Option<Self> {
        let finite = self.exposure.is_finite() && self.frame_time.is_finite() && self.camera_turns.is_finite();
        finite.then(|| Self {
            exposure: self.exposure.clamp(0.0, 0.1),
            frame_time: self.frame_time.max(0.0),
            camera_turns: self.camera_turns.clamp(0.0, 1.0),
            car: self.car.filter(|car| car.to_world.is_finite() && car.half.is_finite()),
        })
    }
}

/// The screen effects a scene asks for. The default asks for none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FocusFilter {
    /// Strength of the additive vignette of the speedbreaker, 0 to 1.
    pub vignette: f32,
    /// Strength of the radial blur of the high-speed and pursuit effect, 0 to 1. Zero draws no blur, and a
    /// backend without the blur (see `Capabilities::radial_blur`) ignores it.
    pub radial_blur: f32,
    /// The centre of the radial blur in UV (0 to 1 on both axes): the middle of the screen.
    pub radial_centre: [f32; 2],
    /// The scene's colour grade and darkening vignette; the neutral default draws nothing.
    pub grade: ScreenGrade,
    pub depth_of_field: Option<DepthOfField>,
}

impl Default for FocusFilter {
    fn default() -> Self {
        Self {
            vignette: 0.0,
            radial_blur: 0.0,
            radial_centre: [0.5, 0.5],
            grade: ScreenGrade::default(),
            depth_of_field: None,
        }
    }
}

impl FocusFilter {
    pub fn sanitized(self) -> Self {
        let pick = |v: f32, fallback: f32, max: f32| match v.is_finite() {
            true => v.clamp(0.0, max),
            false => fallback,
        };
        let centre = |v: f32| pick(v, 0.5, 1.0);
        Self {
            vignette: pick(self.vignette, 0.0, 1.0),
            radial_blur: pick(self.radial_blur, 0.0, 1.0),
            radial_centre: [centre(self.radial_centre[0]), centre(self.radial_centre[1])],
            grade: self.grade.sanitized(),
            depth_of_field: self
                .depth_of_field
                .filter(|d| d.near >= 0.0 && d.far.is_finite() && d.far > d.near && d.clip.is_finite() && d.clip > 0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_focus_planes_disable_the_effect() {
        for (near, far, clip) in [(1.0, 0.0, 1.0), (1.0, 1.0, 0.5), (0.0, f32::NAN, 1.0), (1.0, 5.0, 0.0)] {
            let filter = FocusFilter { depth_of_field: Some(DepthOfField { near, far, clip }), ..Default::default() };
            assert_eq!(filter.sanitized(), FocusFilter::default());
        }
    }

    #[test]
    fn the_default_asks_for_nothing_and_centres_the_blur() {
        let d = FocusFilter::default();
        assert_eq!((d.vignette, d.radial_blur), (0.0, 0.0));
        assert_eq!(d.radial_centre, [0.5, 0.5]);
    }

    #[test]
    fn the_blur_is_clamped_and_its_centre_is_kept_on_screen() {
        let dirty = FocusFilter { radial_blur: 4.0, radial_centre: [-1.0, f32::INFINITY], ..Default::default() };
        let clean = dirty.sanitized();
        assert_eq!(clean.radial_blur, 1.0);
        assert_eq!(clean.radial_centre, [0.0, 0.5]);
        let nan = FocusFilter { radial_blur: f32::NAN, ..Default::default() }.sanitized();
        assert_eq!(nan.radial_blur, 0.0);
    }

    #[test]
    fn the_default_grade_is_neutral_and_a_dirty_one_is_cleaned() {
        assert!(ScreenGrade::default().is_neutral());
        assert!(FocusFilter::default().grade.is_neutral());
        let tinted = ScreenGrade { tint: [1.0, 0.9, 1.0], ..Default::default() };
        assert!(!tinted.is_neutral());
        let dirty = ScreenGrade { edge: [9.0, f32::NAN, -1.0], inner: 3.0, tint: [1.0; 3], contrast: f32::INFINITY };
        let clean = dirty.sanitized();
        assert_eq!(clean.edge, [4.0, 1.0, 0.0]);
        assert_eq!((clean.inner, clean.contrast), (1.0, 1.0));
    }
}

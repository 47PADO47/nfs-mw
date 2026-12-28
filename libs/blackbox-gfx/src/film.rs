//! The look of a film camera: grain, the slight bend of a lens and the colour fringes at its edge. Pure data and the
//! lens geometry, so what is drawn over the picture can follow the bend; the pass itself belongs to the renderer.

/// How far the picture bends at full strength: the share the centre is magnified by.
pub const MAX_BEND: f32 = 0.12;

/// The film effects, each from 0 (off, the default) to 1.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FilmEffects {
    /// Fine animated noise, strongest in the middle tones.
    pub grain: f32,
    /// The barrel bend of a wide lens (see [`LensBend`]).
    pub lens: f32,
    /// Red and blue drifting apart towards the edge of the picture.
    pub fringe: f32,
}

impl FilmEffects {
    /// The values clamped into 0..=1; a non-finite value is off.
    pub fn sanitized(self) -> Self {
        let pick = |v: f32| match v.is_finite() {
            true => v.clamp(0.0, 1.0),
            false => 0.0,
        };
        Self { grain: pick(self.grain), lens: pick(self.lens), fringe: pick(self.fringe) }
    }

    /// Whether any of them is drawn.
    pub fn any(self) -> bool {
        self != Self::default()
    }
}

/// The bend of the picture. The picture shows at `p` what the camera drew at `p * (1 + bend r^2) / (1 + bend)`, with
/// `r` the distance from the centre as a share of the distance to a corner. The corners stay where they are and every
/// other place reads from inside the drawn image, so no border shows.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LensBend(f32);

impl LensBend {
    /// The bend for a strength of [`FilmEffects::lens`].
    pub fn new(strength: f32) -> Self {
        Self(FilmEffects { lens: strength, ..Default::default() }.sanitized().lens * MAX_BEND)
    }

    /// The number the shader takes.
    pub fn amount(self) -> f32 {
        self.0
    }

    /// Where on the picture a place of the drawn image ends up. Both are offsets from the centre in the same unit;
    /// `half` is the offset of the bottom right corner in that unit.
    pub fn shown_at(self, drawn: [f32; 2], half: [f32; 2]) -> [f32; 2] {
        let corner = half[0].hypot(half[1]);
        if self.0 <= 0.0 || corner.is_nan() || corner <= 0.0 {
            return drawn;
        }
        let from = drawn[0].hypot(drawn[1]) / corner;
        if !from.is_finite() || from <= f32::EPSILON {
            return drawn;
        }
        // Solve r (1 + bend r^2) = from (1 + bend). The left side only grows and is convex, so from above it Newton
        // closes in without overshooting.
        let target = from * (1.0 + self.0);
        let mut r = target;
        for _ in 0..8 {
            r -= (r * (1.0 + self.0 * r * r) - target) / (1.0 + 3.0 * self.0 * r * r);
        }
        let scale = r / from;
        [drawn[0] * scale, drawn[1] * scale]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the shader does: the drawn place a place of the picture reads.
    fn drawn_at(bend: LensBend, shown: [f32; 2], half: [f32; 2]) -> [f32; 2] {
        let r2 = (shown[0].powi(2) + shown[1].powi(2)) / (half[0].powi(2) + half[1].powi(2));
        shown.map(|v| v * (1.0 + bend.amount() * r2) / (1.0 + bend.amount()))
    }

    #[test]
    fn a_marker_lands_where_the_lens_shows_its_place() {
        let half = [960.0, 540.0];
        for strength in [0.1, 0.5, 1.0] {
            let bend = LensBend::new(strength);
            for shown in [[0.0, 0.0], [300.0, -200.0], [-960.0, 540.0], [955.0, 0.0], [1500.0, 900.0]] {
                let back = bend.shown_at(drawn_at(bend, shown, half), half);
                assert!((back[0] - shown[0]).abs() < 0.05 && (back[1] - shown[1]).abs() < 0.05, "{back:?} {shown:?}");
            }
        }
    }

    #[test]
    fn the_picture_never_reads_past_the_drawn_image() {
        let (bend, half) = (LensBend::new(1.0), [960.0, 540.0]);
        for step in 0..=40 {
            let along = step as f32 / 20.0 - 1.0;
            for shown in [[960.0, 540.0 * along], [960.0 * along, 540.0]] {
                let [x, y] = drawn_at(bend, shown, half);
                assert!(x.abs() <= 960.001 && y.abs() <= 540.001, "{shown:?} reads {x},{y}");
            }
        }
    }

    #[test]
    fn no_strength_and_bad_values_change_nothing() {
        let at = [123.0, 45.0];
        for strength in [0.0, -1.0, f32::NAN] {
            assert_eq!(LensBend::new(strength).shown_at(at, [960.0, 540.0]), at);
        }
        assert_eq!(LensBend::new(1.0).shown_at(at, [0.0, 0.0]), at);
        assert!(!FilmEffects { grain: f32::NAN, lens: -2.0, fringe: 0.0 }.sanitized().any());
        assert_eq!(FilmEffects { grain: 3.0, ..Default::default() }.sanitized().grain, 1.0);
    }
}

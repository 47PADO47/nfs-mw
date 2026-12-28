//! Paints an icon as one shape: every pixel knows how deep it lies inside the pieces, so where two of them meet there is
//! no seam, no lighter joint and no gap, at any size and any opacity.

use glam::Vec2;

/// The picture's side in pixels: about what the largest icon covers at 2160 lines.
pub const SIDE: u32 = 160;
/// How far the picture reaches past the icon's square on every side, as a share of the square: room for a soft edge.
pub const MARGIN: f32 = 0.08;
/// The width of the soft edge, in pixels of the picture.
const SOFT: f32 = 2.2;
/// The segments of a full circle.
const CIRCLE_SEGMENTS: f32 = 48.0;

/// One piece of an icon.
pub struct Piece {
    form: Form,
    /// Whether it is taken away from what is there instead of added to it.
    cut: bool,
}

enum Form {
    /// Everything nearer than `half` to the line through the points.
    Line {
        points: &'static [(f32, f32)],
        half: f32,
    },
    /// The same round an arc, from one angle to the other in degrees (0 to the right, 90 down).
    Arc {
        centre: (f32, f32),
        radius: f32,
        sweep: (f32, f32),
        half: f32,
    },
    /// What the points enclose, grown by `round` with round corners.
    Area {
        points: &'static [(f32, f32)],
        round: f32,
    },
    /// An upright rectangle from its top left to its bottom right, with round corners.
    Block {
        from: (f32, f32),
        to: (f32, f32),
        round: f32,
    },
    Disc {
        centre: (f32, f32),
        radius: f32,
    },
}

const fn added(form: Form) -> Piece {
    Piece { form, cut: false }
}

pub const fn line(points: &'static [(f32, f32)], half: f32) -> Piece {
    added(Form::Line { points, half })
}

pub const fn arc(centre: (f32, f32), radius: f32, sweep: (f32, f32), half: f32) -> Piece {
    added(Form::Arc { centre, radius, sweep, half })
}

pub const fn area(points: &'static [(f32, f32)], round: f32) -> Piece {
    added(Form::Area { points, round })
}

pub const fn block(from: (f32, f32), to: (f32, f32), round: f32) -> Piece {
    added(Form::Block { from, to, round })
}

pub const fn disc(centre: (f32, f32), radius: f32) -> Piece {
    added(Form::Disc { centre, radius })
}

/// `piece` as a hole in the ones before it.
pub const fn cut(piece: Piece) -> Piece {
    Piece { cut: true, ..piece }
}

/// How much of the pixel at `(u, v)` of the picture (0 to 1 both ways) `pieces` cover.
pub fn coverage(pieces: &[Piece], (u, v): (f32, f32)) -> f32 {
    let reach = 1.0 + 2.0 * MARGIN;
    let at = (Vec2::new(u, v) * 2.0 - 1.0) * reach;
    let depth = pieces.iter().fold(f32::MIN, |depth, piece| match piece.cut {
        true => depth.min(-piece.form.depth(at)),
        false => depth.max(piece.form.depth(at)),
    });
    let soft = SOFT * 2.0 * reach / SIDE as f32;
    let t = (depth / soft + 0.5).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Form {
    /// How far `at` lies inside the form; negative outside it.
    fn depth(&self, at: Vec2) -> f32 {
        match *self {
            Form::Line { points, half } => half - from_line(at, points.iter().map(|&point| Vec2::from(point))),
            Form::Arc { centre, radius, sweep: (from, to), half } => {
                let steps = ((to - from).abs() / 360.0 * CIRCLE_SEGMENTS).ceil().max(2.0);
                let turn = |k: u32| Vec2::from_angle((from + (to - from) * k as f32 / steps).to_radians());
                half - from_line(at, (0..=steps as u32).map(|k| Vec2::from(centre) + radius * turn(k)))
            }
            Form::Area { points, round } => {
                let closed = points.iter().chain(points.first()).map(|&point| Vec2::from(point));
                let away = from_line(at, closed);
                match encloses(points, at) {
                    true => round + away,
                    false => round - away,
                }
            }
            Form::Block { from, to, round } => {
                let (from, to) = (Vec2::from(from), Vec2::from(to));
                let out = (at - (from + to) / 2.0).abs() - (to - from) / 2.0 + round;
                round - out.max(Vec2::ZERO).length() - out.max_element().min(0.0)
            }
            Form::Disc { centre, radius } => radius - at.distance(centre.into()),
        }
    }
}

/// The distance from `at` to the line through `points`.
fn from_line(at: Vec2, points: impl Iterator<Item = Vec2> + Clone) -> f32 {
    let steps = points.clone().zip(points.skip(1));
    steps.fold(f32::MAX, |nearest, (from, to)| {
        let run = to - from;
        let along = ((at - from).dot(run) / run.length_squared().max(1e-9)).clamp(0.0, 1.0);
        nearest.min(at.distance(from + along * run))
    })
}

/// Whether `at` is inside the closed line through `points`: a ray from it to the right crosses the line an odd number of
/// times.
fn encloses(points: &[(f32, f32)], at: Vec2) -> bool {
    let next = points.iter().cycle().skip(1);
    let crossed = |((x0, y0), (x1, y1)): (&(f32, f32), &(f32, f32))| {
        (at.y < *y0) != (at.y < *y1) && at.x < (x1 - x0) * (at.y - y0) / (y1 - y0) + x0
    };
    points.iter().zip(next).filter(|side| crossed(*side)).count() % 2 == 1
}

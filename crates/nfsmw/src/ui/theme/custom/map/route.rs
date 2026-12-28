//! The routes on the map: the GPS route, a bold line in the guide colour with a dot at every bend, and the race's, the plain
//! line it is on the game's own pictures of a race: a dot on it would read as a checkpoint. The stretch already driven is
//! dimmer.
//!
//! The bends are the points a coarse simplification of the whole route keeps ([`bends`]), so a dot stays at its corner
//! while the car drives towards it.

use blackbox_ui::{LineJoin, Polyline, Polylines, Rect};

use super::draw::Stage;
use crate::hud::{NavRoute, RaceRoute};
use crate::ui::theme::custom::art;
use crate::ui::theme::custom::shape::Shape;
use crate::ui::theme::custom::tokens::fade;

/// The route's width at scale 1, HUD units, and how much wider the dark line under it is.
pub const ROUTE_WIDTH: f32 = 3.6;
const UNDER_EXTRA: f32 = 2.6;
/// A bend's dot and the dark ring round it, across, at scale 1, and the least room between two dots.
const DOT: f32 = 7.0;
const DOT_EDGE: f32 = 9.6;
const DOT_ROOM: f32 = 20.0;
/// How far the simplified route may leave the real one, canvas units at scale 1: a smaller bend gets no dot.
const BEND: f32 = 5.0;

/// The colours of a route: the stretch ahead, the stretch behind, and the dark edge of the line and its dots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RouteLook {
    pub ahead: [u8; 4],
    pub behind: [u8; 4],
    pub edge: [u8; 4],
}

/// The GPS route split where the car is: the stretch behind it (start to the car) and ahead of it (the car to the
/// end), both in render space. A route of fewer than two points is all ahead.
pub fn split_route(path: &[[f32; 2]], car: [f32; 2]) -> (Vec<[f32; 2]>, Vec<[f32; 2]>) {
    if path.len() < 2 {
        return (Vec::new(), path.to_vec());
    }
    let (piece, at) = nearest(path, car);
    let mut behind = path[..=piece].to_vec();
    behind.push(at);
    let mut ahead = vec![at];
    ahead.extend_from_slice(&path[piece + 1..]);
    (behind, ahead)
}

/// How long `path` is, metres.
pub fn length(path: &[[f32; 2]]) -> f32 {
    path.windows(2).map(|pair| distance(pair[0], pair[1])).sum()
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The piece of `path` nearest `point` (the index of its first point) and the nearest point on it.
fn nearest(path: &[[f32; 2]], point: [f32; 2]) -> (usize, [f32; 2]) {
    let mut best = (0, path[0], f32::INFINITY);
    for (piece, pair) in path.windows(2).enumerate() {
        let on = nearest_on(pair[0], pair[1], point);
        let gap = distance(point, on);
        if gap < best.2 {
            best = (piece, on, gap);
        }
    }
    (best.0, best.1)
}

/// The point of the segment from `a` to `b` nearest `point`.
fn nearest_on(a: [f32; 2], b: [f32; 2], point: [f32; 2]) -> [f32; 2] {
    let d = [b[0] - a[0], b[1] - a[1]];
    let span = d[0] * d[0] + d[1] * d[1];
    let t = match span > 0.0 {
        true => (((point[0] - a[0]) * d[0] + (point[1] - a[1]) * d[1]) / span).clamp(0.0, 1.0),
        false => 0.0,
    };
    [a[0] + d[0] * t, a[1] + d[1] * t]
}

/// The bends of `path`: the points between its ends that a Douglas-Peucker simplification to `tolerance` metres keeps.
pub fn bends(path: &[[f32; 2]], tolerance: f32) -> Vec<[f32; 2]> {
    let mut kept = Vec::new();
    let mut open = vec![(0, path.len().saturating_sub(1))];
    while let Some((from, to)) = open.pop() {
        let far = |i: usize| distance(path[i], nearest_on(path[from], path[to], path[i]));
        let Some(worst) = (from + 1..to).max_by(|&a, &b| far(a).total_cmp(&far(b))) else { continue };
        if far(worst) <= tolerance {
            continue;
        }
        kept.push(worst);
        open.extend([(from, worst), (worst, to)]);
    }
    kept.sort_unstable();
    kept.into_iter().map(|i| path[i]).collect()
}

/// Pushes the GPS route's strokes onto `lines` and returns its dots: the stretch ahead of `car` in the look's first
/// colour, the stretch behind in its second (skipped when transparent), at depth `z`.
pub fn route_lines(
    route: &NavRoute,
    car: [f32; 2],
    stage: &Stage<'_>,
    look: RouteLook,
    z: f32,
    lines: &mut Polylines,
) -> Shape {
    let (driven, to_go) = split_route(&route.path, car);
    push_route([(&driven, look.behind), (&to_go, look.ahead)], stage, (look.edge, z), lines);
    dots(&route.path, to_go.len(), stage, look, z)
}

/// Pushes the race route's strokes onto `lines`: split `along` metres into the lap when the player's
/// place on it is known, the whole lap ahead otherwise. A lap race's line is already closed
/// (`hud/map_roads/race_route.rs`).
pub fn race_route_lines(
    route: &RaceRoute,
    along: Option<f32>,
    stage: &Stage<'_>,
    look: RouteLook,
    z: f32,
    lines: &mut Polylines,
) {
    let (behind, to_go) = match along {
        Some(along) => route.split(along),
        None => (Vec::new(), route.points().to_vec()),
    };
    push_route([(&behind, look.behind), (&to_go, look.ahead)], stage, (look.edge, z), lines);
}

/// Pushes route stretches (render-space points and a colour) as [`ROUTE_WIDTH`] strokes on a dark line in `edge`; a
/// transparent or one-point stretch is skipped.
fn push_route(
    stretches: [(&[[f32; 2]], [u8; 4]); 2],
    stage: &Stage<'_>,
    (edge, z): ([u8; 4], f32),
    lines: &mut Polylines,
) {
    for (points, colour) in stretches {
        if colour[3] == 0 || points.len() < 2 {
            continue;
        }
        let points: Vec<_> = points.iter().map(|p| stage.view.to_screen(*p)).collect();
        let under = fade(edge, f32::from(colour[3]) / f32::from(u8::MAX));
        for (width, colour, z) in [(ROUTE_WIDTH + UNDER_EXTRA, under, z + 0.4), (ROUTE_WIDTH, colour, z)] {
            let line = Polyline::new(points.clone(), width * stage.scale / art::LINE_BODY, colour)
                .with_join(LineJoin::Mitre { limit: 2.0 })
                .with_texture(art::LINE);
            lines.push(line.with_clip(stage.lines, stage.route_band).with_z(z));
        }
    }
}

/// A dot on every bend of `path` in view, at least [`DOT_ROOM`] apart along it, dimmer where it lies behind: the last
/// `ahead` points of the path are still to come.
fn dots(path: &[[f32; 2]], ahead: usize, stage: &Stage<'_>, look: RouteLook, z: f32) -> Shape {
    let mut shape = Shape::new().upright().at_depth(z - 0.3);
    if path.len() < 3 || stage.view.scale <= 0.0 {
        return shape;
    }
    let first_ahead = path.len().saturating_sub(ahead);
    let mut last = None;
    for bend in bends(path, BEND * stage.scale / stage.view.scale) {
        let at = stage.view.to_screen(bend);
        if last.is_some_and(|last| at.distance(last) < DOT_ROOM * stage.scale) {
            continue;
        }
        last = Some(at);
        let shown = stage.lines.fade(at, stage.route_band);
        if shown <= 0.0 {
            continue;
        }
        let coming = path.iter().position(|p| *p == bend).is_none_or(|i| i >= first_ahead);
        let tint = match coming {
            true => look.ahead,
            false => look.behind,
        };
        let across = |size: f32| Rect::new(at.x, at.y, size * stage.scale, size * stage.scale);
        shape = shape.texture(art::DISC, across(DOT_EDGE), fade(look.edge, shown)).texture(
            art::DISC,
            across(DOT),
            fade(tint, shown),
        );
    }
    shape
}

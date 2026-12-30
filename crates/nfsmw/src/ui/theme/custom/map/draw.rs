//! The overlay's shapes: the marks (`marks.rs`) and the player's arrowhead, each in a token colour from the skin, faded
//! by its alpha. The routes are `route.rs`'s.
//!
//! Every shape is quads: a solid mark is a `Rounded` disc or square, a hollow one a ring of `Polyline` strokes. A mark
//! outside the map is not drawn, and one in the soft edge fades with the roads, except the marks that stay in view
//! (the next checkpoint, cameras and the route's end). A distant camera fades on the rim.

use blackbox_ui::{
    Clip, Component, Image, LayoutCx, LineJoin, Polyline, Rect, Rounded, Skin, Tokens, UiTree, token_keys,
};
use glam::Vec2;

use super::icons;
use super::marks::{Mark, MarkKind};
use super::view::{MapView, pin};
use crate::ui::theme::custom::art;
use crate::ui::theme::custom::notify::icon::icon;
use crate::ui::theme::custom::tokens::fade;
use crate::ui::theme::original::FrameCell;

/// The player's arrowhead across at scale 1, on the on-screen map and on the panel, and how much larger the dark
/// edge round it is.
pub const ARROW_SIZE: f32 = 19.0;
pub const SMALL_ARROW_SIZE: f32 = 16.0;
const ARROW_EDGE: f32 = 1.22;
/// A hollow mark's stroke at scale 1, and the points of its ring.
const RING_WIDTH: f32 = 1.5;
const RING_POINTS: usize = 16;

/// What every shape of one frame shares: the projection, the map's shape and what its strokes stay inside, with the roads'
/// and the route's soft edges, the region a pinned mark is held in, and the HUD scale.
#[derive(Clone, Copy, Debug)]
pub struct Stage<'a> {
    pub view: &'a MapView,
    pub clip: Clip,
    pub lines: Clip,
    pub band: f32,
    pub route_band: f32,
    pub inner: Clip,
    /// How far the map reaches from the car, canvas units.
    pub reach: f32,
    pub scale: f32,
}

/// The game's icons for the marks: the frame's HUD tree they are found in, and the clock the cop's light
/// bar runs on (held at one colour with motion `reduced`). Without it every mark is its shape.
#[derive(Clone, Copy)]
pub struct Art<'a> {
    /// The cell `tree` came from, for the map that shows the game's objects as they are (`game.rs`).
    pub frame: &'a FrameCell,
    pub tree: &'a UiTree,
    pub elapsed_s: f32,
    pub reduced: bool,
}

impl Art<'_> {
    /// The light bar's tick ([`LIGHT_BAR_TICK_SECONDS`] long).
    fn tick(&self) -> u32 {
        if self.reduced {
            return 0;
        }
        (self.elapsed_s.max(0.0) / LIGHT_BAR_TICK_SECONDS) as u32
    }
}

/// The theme's own, calmer light bar step, seconds: the game's minimap steps once per frame at 60 fps
/// (`hud::TICK_SECONDS`), which the theme's map does not copy.
const LIGHT_BAR_TICK_SECONDS: f32 = 0.1;

/// The next checkpoint's icon is this much larger than the others, so it stands out among the checkpoints.
const NEXT_GAIN: f32 = 1.25;

/// The colour of the skin key `key`: the active theme's token (`theme.*`), or the neutral default's when the skin lacks
/// it (`Tokens::colour_in`). The map names only theme keys, so no colour of it is fixed.
pub fn colour(cx: &LayoutCx<'_>, key: &str) -> [u8; 4] {
    Tokens::colour_in(cx.skin, key)
}

/// A mark's shape, sizes at scale 1 in HUD units.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Dot(f32),
    Square(f32),
    Ring(f32),
    /// A ring with a dot in it.
    Target(f32),
    Diamond(f32),
    /// A barrier on a dark disc.
    Barrier(f32),
}

/// The shape and the theme token (`theme.*` skin key) of a kind of mark.
fn look(kind: MarkKind) -> (Shape, &'static str) {
    match kind {
        MarkKind::NextCheckpoint => (Shape::Target(9.0), token_keys::GUIDE),
        MarkKind::Checkpoint => (Shape::Dot(4.0), token_keys::GUIDE),
        MarkKind::SpeedTrap => (Shape::Dot(4.0), token_keys::CAUTION),
        MarkKind::Racer => (Shape::Dot(4.0), token_keys::LINE_MINOR),
        MarkKind::Challenger => (Shape::Target(10.0), token_keys::SUCCESS),
        MarkKind::Target => (Shape::Diamond(7.0), token_keys::GUIDE),
        MarkKind::Race => (Shape::Diamond(6.0), token_keys::SECONDARY),
        MarkKind::SafeHouse => (Shape::Square(6.0), token_keys::SUCCESS),
        MarkKind::Shop => (Shape::Dot(5.0), token_keys::LINE),
        MarkKind::Cop => (Shape::Dot(6.0), token_keys::DANGER),
        MarkKind::Helicopter => (Shape::Target(8.0), token_keys::DANGER),
        MarkKind::LastKnown => (Shape::Ring(8.0), token_keys::DANGER),
        MarkKind::Roadblock => (Shape::Barrier(15.0), token_keys::CAUTION),
    }
}

/// Pushes the shapes of `marks` onto `out`, each at its own alpha times `alpha`, at depth `z`.
///
/// With `art` a mark is the game's own icon where the package has one for it, and its shape otherwise.
pub fn draw_marks(
    marks: &[Mark],
    stage: &Stage<'_>,
    (alpha, z): (f32, f32),
    art: Option<&Art<'_>>,
    cx: &LayoutCx<'_>,
    out: &mut Vec<Box<dyn Component>>,
) {
    for mark in marks {
        let mut projected = stage.view.to_screen(mark.at);
        if mark.kind == MarkKind::Challenger {
            projected = crate::hud::offer_position(projected, stage.view.centre, stage.scale);
        }
        let (held, past) = pin(projected, stage.view.centre, stage.inner);
        let (at, edge) = match mark.kind.pinned() {
            true if mark.kind == MarkKind::SpeedTrap => (held, blackbox_minimap::rim_alpha(past)),
            true => (held, 1.0),
            false => (projected, stage.clip.fade(projected, stage.band)),
        };
        if !mark.kind.pinned() && !stage.clip.contains(projected) {
            continue;
        }
        let alpha = mark.alpha * alpha * edge;
        if alpha <= 0.0 {
            continue;
        }
        if let Some(art) = art
            && icon_part(mark, (at, stage), (alpha, z), (art, cx), out)
        {
            continue;
        }
        mark_parts(mark.kind, at, (alpha, z), stage.scale, cx, out);
    }
}

/// The clockwise turn from up, in radians, of the canvas direction `direction`.
pub fn clockwise_from_up(direction: Vec2) -> f32 {
    direction.x.atan2(-direction.y)
}

/// Pushes the game's icon for `mark` at `at`, and says whether the package had one. The checkpoints and the route's end
/// take the route's colour, a cop its light bar's, and the interiors the game's tint where the package's icon is plain
/// white; anything else keeps the icon's own colour.
fn icon_part(
    mark: &Mark,
    (at, stage): (Vec2, &Stage<'_>),
    (alpha, z): (f32, f32),
    (art, cx): (&Art<'_>, &LayoutCx<'_>),
    out: &mut Vec<Box<dyn Component>>,
) -> bool {
    let Some(name) = icons::object(mark.kind, mark.variant) else { return false };
    let Some(icon) = icons::find(art.tree, &name) else { return false };
    let package = [icon.colour[0], icon.colour[1], icon.colour[2], 255];
    let colour = match mark.kind {
        MarkKind::Challenger => crate::hud::CHALLENGER_TINT,
        MarkKind::NextCheckpoint | MarkKind::Checkpoint | MarkKind::Target => colour(cx, token_keys::GUIDE),
        MarkKind::Cop => icons::tint(mark.kind, mark.variant, art.tick(), cx.skin).unwrap_or(package),
        _ if package[..3] == [255; 3] => icons::tint(mark.kind, mark.variant, art.tick(), cx.skin).unwrap_or(package),
        _ => package,
    };
    let gain = match mark.kind {
        MarkKind::Challenger => 1.25,
        MarkKind::NextCheckpoint => NEXT_GAIN,
        _ => 1.0,
    };
    let turn = mark.heading.map_or(0.0, |heading| clockwise_from_up(stage.view.direction(heading)));
    let size = icon.size * stage.scale * gain;
    let mut image = Image::raw(icon.texture).with_tint(fade(colour, alpha)).with_z(z).with_rotation(turn);
    image.layout(cx, Rect::new(at.x, at.y, size.x, size.y));
    out.push(Box::new(image));
    true
}

/// Pushes the shape of a mark of `kind` at `at` (canvas units) onto `out`, at `alpha` and depth `z`, sized for the
/// scale `scale`: what [`draw_marks`] draws for one mark, and what a legend shows beside the kind's name.
pub fn mark_parts(
    kind: MarkKind,
    at: Vec2,
    (alpha, z): (f32, f32),
    scale: f32,
    cx: &LayoutCx<'_>,
    out: &mut Vec<Box<dyn Component>>,
) {
    let (shape, key) = look(kind);
    shape_parts(shape, key, at, (alpha, z), scale, cx, out);
}

/// The parts of one shape at `at`.
fn shape_parts(
    shape: Shape,
    key: &'static str,
    at: Vec2,
    (alpha, z): (f32, f32),
    scale: f32,
    cx: &LayoutCx<'_>,
    out: &mut Vec<Box<dyn Component>>,
) {
    let stroke = fade(colour(cx, key), alpha);
    match shape {
        Shape::Dot(size) => out.push(Box::new(disc(key, at, size * scale, size * scale / 2.0, (alpha, z), cx))),
        Shape::Square(size) => out.push(Box::new(disc(key, at, size * scale, scale, (alpha, z), cx))),
        Shape::Ring(size) => out.push(Box::new(ring(at, size * scale / 2.0, RING_WIDTH * scale, stroke, z))),
        Shape::Target(size) => {
            out.push(Box::new(ring(at, size * scale / 2.0, RING_WIDTH * scale, stroke, z)));
            out.push(Box::new(disc(key, at, size * scale / 3.0, size * scale / 6.0, (alpha, z), cx)));
        }
        Shape::Diamond(size) => {
            let r = size * scale / 2.0;
            let corners = [Vec2::NEG_Y, Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y, Vec2::X];
            let points = corners.iter().map(|corner| at + *corner * r).collect();
            let line = Polyline::new(points, 2.0 * scale, stroke).with_join(LineJoin::Mitre { limit: 3.0 });
            out.push(Box::new(line.with_z(z)));
        }
        Shape::Barrier(size) => {
            let side = size * scale;
            out.push(Box::new(disc(token_keys::OVERLAY, at, side, side / 2.0, (alpha, z + 0.1), cx)));
            let inside = Rect::new(at.x, at.y + 0.04 * side, 0.58 * side, 0.58 * side);
            out.push(Box::new(icon("roadblock", inside, stroke, z)));
        }
    }
}

/// A filled rounded square `size` across with corners of `radius` round `at`, in the skin colour `key` at `alpha`: a
/// disc when the radius is half the size.
fn disc(key: &'static str, at: Vec2, size: f32, radius: f32, (alpha, z): (f32, f32), cx: &LayoutCx<'_>) -> Rounded {
    let skin = Skin::new().with_colour(key, fade(colour(cx, key), alpha));
    Rounded::at_depth(key, Rect::new(at.x, at.y, size, size), radius, z, &LayoutCx::new(&skin, cx.time_s))
}

/// A ring of `radius` round `at`, stroked `width` wide in `colour`, at depth `z`.
pub fn ring(at: Vec2, radius: f32, width: f32, colour: [u8; 4], z: f32) -> Polyline {
    let points = (0..=RING_POINTS + 1)
        .map(|i| {
            let angle = i as f32 / RING_POINTS as f32 * std::f32::consts::TAU;
            at + Vec2::new(angle.cos(), angle.sin()) * radius
        })
        .collect();
    Polyline::new(points, width, colour).with_join(LineJoin::Bevel).with_z(z)
}

/// The player's arrowhead at `at` pointing along `direction`: solid, in the first tone, over a dark edge in the second.
pub fn arrow(
    at: Vec2,
    direction: Vec2,
    size: f32,
    (tone, edge): ([u8; 4], [u8; 4]),
    (z, cx): (f32, &LayoutCx<'_>),
) -> [Image; 2] {
    [(size * ARROW_EDGE, edge, z + 0.5), (size, tone, z)].map(|(size, tint, z)| {
        let turn = clockwise_from_up(direction);
        let mut image = Image::raw(art::CHEVRON).with_tint(tint).with_z(z).with_rotation(turn);
        image.layout(cx, Rect::new(at.x, at.y, size, size));
        image
    })
}

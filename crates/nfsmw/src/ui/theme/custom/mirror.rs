//! The rear-view mirror of the Custom look (slot `PoliceRadar`, [`super::radar`]; `docs/specs/custom-hud/radar.md`
//! section 3): the picture in a thin rim with round corners at the top edge of the screen, and the police detector's
//! lights along its lower edge, as the original has its detector built into the mirror.
//!
//! The picture is the one the original's mirror shows (`app::mirror`); it comes, goes and fades with the original's frame,
//! which the HUD package has and this look does not draw.

use blackbox_ui::{DrawList, Rect};
use glam::Vec2;

use super::art;
use super::feed::CustomFeed;
use super::layout::HudBox;
use super::parts::Parts;
use super::shape::{Rgba, Shape};
use super::tokens::keys;
use crate::ui::present::blackbox::{MIRROR_PICTURE, mirror_frame_opacity};

/// The glass at scale 1, how round its corners are, and how far under the window's top it is at every scale.
const GLASS: (f32, f32) = (178.0, 45.0);
const CORNER: f32 = 8.0;
const TOP: f32 = 7.0;
/// The rim round the glass: how far it reaches over the glass and out of it, and how dark it is.
const RIM: (f32, f32) = (1.0, 1.5);
const RIM_DARK: f32 = 0.92;
/// The fine light line on the rim: how wide it is, and its share of the text's colour.
const LINE: f32 = 0.55;
const LINE_LIGHT: f32 = 0.42;
/// The shadow outside the rim and the one the rim throws on the glass: how far each reaches and how dark it starts.
const SHADOW: (f32, f32) = (6.0, 0.42);
const INNER: (f32, f32) = (5.0, 0.38);
/// The room round the glass in the rim's picture.
const MARGIN: f32 = RIM.1 + SHADOW.0;
/// How many level strips the picture is cut into at a round corner. The rim covers their steps.
const STRIPS: usize = 10;
/// The depths: over the on-screen map, under the detector's lights and the calls.
const GLASS_Z: f32 = 54.8;
const RIM_Z: f32 = 54.4;

/// Half the length of the row of lights, how far its middle is under the glass, and a light's width and height.
const ROW: f32 = 74.0;
const ROW_DOWN: f32 = 5.4;
const LIGHT: (f32, f32) = (4.6, 2.2);
/// The strip the row stands on: how far it goes past the row's ends, how far it reaches behind the glass and how far it
/// comes out under it; and how round its corners are.
const LIP: (f32, f32, f32) = (5.0, -7.0, 9.0);
const LIP_CORNER: f32 = 4.5;
/// The strip at scale 1, and its shadow: how far it reaches past the strip and how dark it starts.
const LIP_SIZE: (f32, f32) = (2.0 * (ROW + LIP.0), LIP.2 - LIP.1);
const LIP_SHADOW: (f32, f32) = (4.0, 0.35);
/// How far under the glass the arrowhead's middle is.
const ARROW_DOWN: f32 = 13.6;
/// How far under the glass everything of the detector ends.
const DETECTOR: f32 = 19.0;

/// The glass in `frame`.
pub fn glass(frame: &HudBox) -> Rect {
    let content = frame.content();
    let (w, h) = (GLASS.0 * frame.scale(), GLASS.1 * frame.scale());
    Rect::new(content.x, content.min_y() + TOP + h / 2.0, w, h)
}

/// How far under the safe area's top the mirror ends, at scale 1: 0 without it.
pub fn down(feed: &CustomFeed) -> f32 {
    let frame = feed.frame();
    match feed.mirror {
        true => under(&frame, RIM.1),
        false => 0.0,
    }
}

/// How far under the safe area's top the detector in the mirror's edge ends, at scale 1.
pub fn detector_down(frame: &HudBox) -> f32 {
    under(frame, DETECTOR)
}

/// The place `units` under the glass, as units at scale 1 under the safe area's top.
fn under(frame: &HudBox, units: f32) -> f32 {
    (glass(frame).max_y() - frame.safe().min_y()) / frame.scale() + units
}

/// How much of the original's mirror shows in `frame`, its nodes: 0 while the package hides it.
pub fn opacity(frame: &DrawList) -> f32 {
    mirror_frame_opacity(frame.iter())
}

/// The mirror in `parts`, at `opacity`. It is as solid as that whatever the HUD's opacity is: a mirror that is seen
/// through shows two roads at once.
pub fn draw(parts: &mut Parts<'_>, frame: &HudBox, opacity: f32) {
    let glass = glass(frame);
    let solid = |colour: Option<Rgba>, share: f32| {
        let [r, g, b, _] = colour.unwrap_or([0; 4]);
        [r, g, b, (255.0 * share * opacity).round() as u8]
    };
    let white = solid(Some([255; 4]), 1.0);
    let mut picture = Shape::new().upright().at_depth(GLASS_Z);
    for (rect, uv) in strips(glass, CORNER * frame.scale()) {
        picture = picture.part_of(MIRROR_PICTURE, rect, uv, [white; 4]);
    }
    parts.shape(picture);
    let skin = parts.cx().skin;
    let (ink, text) = (solid(skin.colour(keys::INK), 1.0), solid(skin.colour(keys::TEXT), LINE_LIGHT));
    let mut rim = Shape::new().upright().at_depth(RIM_Z);
    let reach = Vec2::new(GLASS.0 / 2.0 + MARGIN, GLASS.1 / 2.0 + MARGIN) * frame.scale();
    for (key, colour) in [(art::MIRROR_RIM, ink), (art::MIRROR_LINE, text)] {
        // The art is the top left quarter: the others are its reflections.
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let at = Rect::new(glass.x + sx * reach.x / 2.0, glass.y + sy * reach.y / 2.0, reach.x, reach.y);
            let (u, v) = (ends(sx), ends(sy));
            rim = rim.part_of(key, at, [u.0, v.0, u.1, v.1], [colour; 4]);
        }
    }
    parts.shape(rim);
}

/// The picture's range over a quarter on `side` (-1 the first, 1 its reflection).
fn ends(side: f32) -> (f32, f32) {
    match side < 0.0 {
        true => (0.0, 1.0),
        false => (1.0, 0.0),
    }
}

/// The glass cut into level strips that follow its round corners, each with its part of the picture. None overlaps.
fn strips(glass: Rect, corner: f32) -> Vec<(Rect, [f32; 4])> {
    let step = corner / STRIPS as f32;
    let strip = |top: f32, bottom: f32, inset: f32| {
        let (w, h) = (glass.w - 2.0 * inset, bottom - top);
        let rect = Rect::new(glass.x, glass.min_y() + (top + bottom) / 2.0, w, h);
        (rect, [inset / glass.w, top / glass.h, 1.0 - inset / glass.w, bottom / glass.h])
    };
    let mut out = vec![strip(corner, glass.h - corner, 0.0)];
    for i in 0..STRIPS {
        let (top, bottom) = (i as f32 * step, (i + 1) as f32 * step);
        let away = corner - (top + bottom) / 2.0;
        let inset = corner - (corner * corner - away * away).sqrt();
        out.push(strip(top, bottom, inset));
        out.push(strip(glass.h - bottom, glass.h - top, inset));
    }
    out
}

/// The size of the rim's two pictures, pixels: a quarter of the frame at 6 a unit.
pub const ART: (u32, u32) = ((6.0 * (GLASS.0 / 2.0 + MARGIN)) as u32, (6.0 * (GLASS.1 / 2.0 + MARGIN)) as u32);

/// How far the place `u`, `v` of the rim's quarter picture is outside the glass's edge, units: negative on the glass.
fn outside(u: f32, v: f32) -> f32 {
    let half = Vec2::new(GLASS.0, GLASS.1) / 2.0;
    let from_middle = Vec2::new((1.0 - u) * (half.x + MARGIN), (1.0 - v) * (half.y + MARGIN));
    let past = from_middle - half + CORNER;
    past.max(Vec2::ZERO).length() + past.max_element().min(0.0) - CORNER
}

/// How dark the rim is at a place of its picture ([`art::MIRROR_RIM`]), with the shadow outside and the one on the glass.
pub fn rim_at(u: f32, v: f32) -> f32 {
    let out = outside(u, v);
    let soft = |gone: f32| (1.0 - gone).clamp(0.0, 1.0).powi(2);
    let rim = RIM_DARK * band(out, -RIM.0, RIM.1);
    let shade = match out > 0.0 {
        true => SHADOW.1 * soft((out - RIM.1).max(0.0) / SHADOW.0),
        false => INNER.1 * soft((-RIM.0 - out).max(0.0) / INNER.0),
    };
    rim.max(shade)
}

/// How bright the light line is at a place of its picture ([`art::MIRROR_LINE`]): a little fainter down the sides.
pub fn line_at(u: f32, v: f32) -> f32 {
    let out = outside(u, v);
    band(out, RIM.1 - LINE - 0.35, RIM.1 - 0.35)
}

/// 1 between `from` and `to`, with an edge a quarter of a unit wide.
fn band(at: f32, from: f32, to: f32) -> f32 {
    let inside = (at - from).min(to - at);
    (inside / 0.25 + 0.5).clamp(0.0, 1.0)
}

/// Where the detector's light at the share `along` of its reach stands (-1 the far left, 1 the far right), and where its
/// arrowhead does.
pub fn light_place(frame: &HudBox, along: f32) -> (Vec2, Vec2) {
    let glass = glass(frame);
    let s = frame.scale();
    let x = glass.x + along * ROW * s;
    (Vec2::new(x, glass.max_y() + ROW_DOWN * s), Vec2::new(x, glass.max_y() + ARROW_DOWN * s))
}

/// The dark strip the row of lights stands on, which hangs from behind the glass.
pub fn lip(frame: &HudBox) -> Rect {
    let glass = glass(frame);
    let s = frame.scale();
    let (past, top, foot) = LIP;
    Rect::new(glass.x, glass.max_y() + (top + foot) / 2.0 * s, 2.0 * (ROW + past) * s, (foot - top) * s)
}

/// The size of the strip's picture, pixels: the strip and its shadow at 6 a unit.
pub const LIP_ART: (u32, u32) =
    ((6.0 * (LIP_SIZE.0 + 2.0 * LIP_SHADOW.0)) as u32, (6.0 * (LIP_SIZE.1 + 2.0 * LIP_SHADOW.0)) as u32);

/// Where the strip's picture goes in `frame`.
pub fn lip_picture(frame: &HudBox) -> Rect {
    let lip = lip(frame);
    let round = 2.0 * LIP_SHADOW.0 * frame.scale();
    Rect { w: lip.w + round, h: lip.h + round, ..lip }
}

/// How dark the strip is at a place of its picture ([`art::MIRROR_LIP`]).
pub fn lip_at(u: f32, v: f32) -> f32 {
    let half = Vec2::new(LIP_SIZE.0, LIP_SIZE.1) / 2.0;
    let from_middle = Vec2::new((2.0 * u - 1.0).abs(), (2.0 * v - 1.0).abs()) * (half + LIP_SHADOW.0);
    let past = from_middle - half + LIP_CORNER;
    let out = past.max(Vec2::ZERO).length() + past.max_element().min(0.0) - LIP_CORNER;
    let body = (0.5 - out / 0.25).clamp(0.0, 1.0);
    body.max(LIP_SHADOW.1 * (1.0 - out / LIP_SHADOW.0).clamp(0.0, 1.0).powi(2))
}

/// The size of a light in the row, `longer` for the one at the target.
pub fn light_size(longer: bool) -> (f32, f32) {
    match longer {
        true => (LIGHT.0, 1.7 * LIGHT.1),
        false => LIGHT,
    }
}

#[cfg(test)]
#[path = "mirror_tests.rs"]
mod tests;

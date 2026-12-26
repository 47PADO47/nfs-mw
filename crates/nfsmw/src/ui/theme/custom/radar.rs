//! The police detector (slot `PoliceRadar`; `docs/specs/custom-hud/radar.md`): a small fan of lights at the top centre that
//! covers what the detector sees ahead of the car, 45 degrees to each side. It says what the original's detector says, and
//! at the same moments: always while driving free and in the cool-down, and nothing in a chase.
//!
//! - **Where the cop is:** the lights start at its side of the fan, and the arrowhead under them points at it.
//! - **A speed camera:** the same run in the accent, which never turns to danger, round the sign of a camera; the arrowhead
//!   is small and stands between the sign and the lights.
//! - **How near it is:** the lights run out over the fan from there, faster the nearer the cop is, and turn from the
//!   police's blue to the danger colour. Each run starts with the detector's click (`hud/radar.rs`).
//! - **Nothing seen:** the fan is dark and dimmed, without the arrowhead.
//!
//! The slot also has the rear-view mirror ([`super::mirror`]), as the original's detector is built into it. With the mirror
//! on there is no fan: the same lights are a row along the mirror's lower edge, with the arrowhead under them.

use blackbox_ui::{Component, DrawList, LayoutCx, Rect};
use glam::Vec2;

use super::art;
use super::dial::way;
use super::feed::{CustomFeed, CustomFeedCell};
use super::layout::{Anchor, HudBox};
use super::map::draw::arrow as map_arrow;
use super::memory::{Frame, Mark};
use super::mirror;
use super::mode::HudMode;
use super::notify::icon::icon;
use super::parts::{Drawn, Parts};
use super::pursuit::end_card::end_kind;
use super::shape::{Rgba, Shape, clear, mix};
use super::tokens::{Motion, keys, ramp};
use crate::hud::{HudState, RadarHud, RadarTarget};
use crate::ui::theme::original::{FengSubtree, FrameCell};
use crate::ui::theme::remastered::reveal;

/// The fan at scale 1: its box, the radius of the lights' outer ends, how far it opens to each side, and the lights a side
/// has beside the middle one.
const SIZE: (f32, f32) = (94.0, 34.0);
const RADIUS: f32 = 58.0;
const OPEN: f32 = 47.0;
const SIDE: usize = 11;
/// A light: its width, its length, and what the one at the cop's side is longer by.
const LIGHT: (f32, f32) = (2.4, 7.5);
const LONGER: f32 = 3.0;
/// The dark edge round a light, which keeps it readable on a bright sky, and how dark it is.
const EDGE: (f32, f32) = (1.5, 0.5);
/// The arrowhead: how far under the lights' outer ends its middle is, and its size.
const ARROW_DOWN: f32 = 24.0;
const ARROW: f32 = 15.0;
/// The same for a camera, whose arrowhead goes round its sign: the arrowhead's place and size, then the sign's.
const CAMERA_ARROW: (f32, f32) = (16.5, 8.0);
const CAMERA_SIGN: (f32, f32) = (29.0, 13.0);
/// The dark band the lights stand on: how far it goes round them, how round its corners are and how dark it is; then how far
/// its shadow reaches past it, and the shadow's share of the dark.
const BAND: f32 = 2.8;
const BAND_CORNER: f32 = 2.6;
const BAND_DARK: f32 = 0.62;
const BAND_SHADOW: (f32, f32) = (6.0, 0.4);
/// The box of the band's picture, and how far over the middle of the lights' circle its top is.
const BAND_BOX: (f32, f32) = (112.0, 44.0);
const BAND_TOP: f32 = 67.0;
/// A light that is off, and the whole fan while the detector sees nothing.
const OFF: f32 = 0.3;
const IDLE: f32 = 0.6;
/// The share of a cycle a run takes: the whole fan is lit for the rest of it, which the last lights need to be seen.
const RUN: f32 = 0.9;
/// The light that is left at the far end of a run.
const FAR_END: f32 = 0.6;
/// The shares of the range between which the blue turns to the danger colour: 125 and 65 metres.
const FAR: f32 = 0.42;
const NEAR: f32 = 0.22;
/// In the mirror's edge: the size of the arrowhead, of a camera's and of its sign, and how far those two are apart.
const ROW_ARROW: f32 = 10.0;
const ROW_CAMERA: (f32, f32, f32) = (7.0, 10.0, 10.5);
/// The strip under the row: how far it fades out past its ends, and how far its shadow goes under it.
const LIP_END: f32 = 7.0;
const LIP_SHADOW: f32 = 2.5;
/// The depths: over the on-screen map, under the calls.
const BAND_Z: f32 = 54.0;
const EDGE_Z: f32 = 53.5;
const LIGHT_Z: f32 = 53.0;

/// What the detector does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detector {
    /// It is not on the screen.
    Off,
    /// It sees nothing.
    Idle,
    /// It sees a cop or a speed camera.
    Seen,
}

impl Detector {
    /// What it does for `hud`. A chase silences it until the cops have lost the car, as the original's; a world without a
    /// police, a drag strip and the countdown have none. It leaves the top to the card of a chase's end and of a takedown.
    pub fn of(hud: &HudState) -> Self {
        let chased = hud.pursuit.is_some_and(|pursuit| !pursuit.cooldown_shown());
        let counting = hud.race.is_some_and(|race| race.count.is_some());
        let ended = hud.context.pursuit_end.as_ref().and_then(|end| end_kind(end, hud.busted_overlay)).is_some();
        let carded = ended || hud.message.as_ref().is_some_and(|message| message.wreck.is_some());
        match (chased || counting || carded || hud.second_world || hud.drag, hud.radar) {
            (true, _) => Self::Off,
            (false, None) => Self::Idle,
            (false, Some(_)) => Self::Seen,
        }
    }

    fn opacity(self) -> f32 {
        match self {
            Self::Off => 0.0,
            Self::Idle => IDLE,
            Self::Seen => 1.0,
        }
    }
}

/// The Custom `PoliceRadar` component.
pub struct PoliceRadar {
    feed: CustomFeedCell,
    /// The original's mirror, which says when the mirror shows and how strongly. `None` without the HUD package.
    mirror: Option<FengSubtree>,
    drawn: Drawn,
}

impl PoliceRadar {
    /// The detector for `feed`, whose mirror shows while the one of the HUD package in `frame` does.
    pub fn new(feed: CustomFeedCell, frame: Option<&FrameCell>) -> Self {
        let mirror = frame.map(|frame| FengSubtree::hud(frame, crate::hud::roots::mirror()));
        Self { feed, mirror, drawn: Drawn::default() }
    }

    /// How much of the mirror shows, 0 to 1.
    fn mirror_opacity(&self, feed: &CustomFeed) -> f32 {
        match (&self.mirror, feed.mirror) {
            (_, false) => 0.0,
            (None, true) => 1.0,
            (Some(original), true) => {
                let mut nodes = DrawList::new();
                original.build(&mut nodes);
                mirror::opacity(&nodes)
            }
        }
    }
}

impl Component for PoliceRadar {
    /// The fan places itself in the HUD's frame, not in `bounds`.
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        let feed = self.feed.get();
        let frame = feed.frame();
        let mut parts = Parts::new(cx, frame, &feed.settings);
        let opacity = self.mirror_opacity(&feed);
        if opacity > 0.0 {
            mirror::draw(&mut parts, &frame, opacity);
        }
        self.drawn = parts.finish().then(draw(&feed, &self.feed.memory().frame(&feed), cx));
    }

    fn build(&self, out: &mut DrawList) {
        self.drawn.build(out);
    }
}

/// How much of the top centre is taken at scale 1, for the calls under it: by the mirror, and by the detector while it is
/// there.
pub fn taken(feed: &CustomFeed) -> f32 {
    match (Detector::of(&feed.hud), feed.mirror) {
        (Detector::Off, _) => mirror::down(feed),
        (Detector::Idle | Detector::Seen, true) => mirror::detector_down(&feed.frame()),
        (Detector::Idle | Detector::Seen, false) => SIZE.1,
    }
}

/// How strong the fan is `now`: it goes over from what it did before.
fn strength(mark: Option<Mark<Detector>>, now: f32, motion: &Motion) -> f32 {
    let Some(mark) = mark else { return 0.0 };
    let from = mark.previous.map_or(0.0, Detector::opacity);
    from + (mark.value.opacity() - from) * ramp(now - mark.since, motion.fade_out)
}

/// The detector of the frame.
fn draw(feed: &CustomFeed, frame: &Frame, cx: &LayoutCx<'_>) -> Drawn {
    let motion = Motion::for_settings(&feed.settings);
    let strength = strength(frame.marks.radar, frame.now, &motion);
    if strength <= 0.0 || frame.mode() == HudMode::Hidden {
        return Drawn::default();
    }
    let hud = feed.frame();
    let mut parts = Parts::new(cx, hud, &feed.settings);
    parts.fade(strength);
    let sight = feed.hud.radar.filter(|_| Detector::of(&feed.hud) == Detector::Seen);
    let run = sight.map(|radar| Run::of(radar, feed.radar_beat));
    let off = parts.colour(keys::TEXT, OFF);
    let hue = sight.zip(run).map_or(off, |(radar, run)| match radar.target {
        RadarTarget::Cop => mix(parts.colour(keys::POLICE, 1.0), parts.colour(keys::DANGER, 1.0), run.danger),
        RadarTarget::Camera => parts.colour(keys::ACCENT, 1.0),
    });
    let flash = 1.0 - ramp(feed.radar_beat, motion.pulse / 2.0);
    let seen = Seen { sight: sight.zip(run), hue, off, flash, moves: motion.pulse_moves };
    match feed.mirror {
        true => row(&mut parts, &hud, &seen),
        false => fan(&mut parts, &seen),
    }
    parts.finish()
}

/// What the detector shows: the target with the run of the lights for it, the colour of a light that is lit and of one that
/// is off, and the flash of the click, which goes from 1 to 0, and whether it moves the arrowhead.
struct Seen {
    sight: Option<(RadarHud, Run)>,
    hue: Rgba,
    off: Rgba,
    flash: f32,
    moves: bool,
}

impl Seen {
    /// The colour of the light at the bearing `at`, and whether it is the one at the target.
    fn light(&self, at: f32) -> (Rgba, bool) {
        let lit = self.sight.map_or(0.0, |(_, run)| run.light(at));
        (mix(self.off, self.hue, lit), self.sight.is_some_and(|(_, run)| run.starts_at(at)))
    }
}

/// The detector as a fan at the top of the screen.
fn fan(parts: &mut Parts<'_>, seen: &Seen) {
    let place = parts.place(Anchor::TopCentre, (0.0, 0.0), SIZE);
    let unit = parts.scale();
    // The middle of the circle the lights stand on.
    let hub = Vec2::new(place.x, place.min_y() + RADIUS * unit);
    band(parts, hub);
    let edge = parts.colour(keys::INK, EDGE.1);
    for at in lights() {
        let (colour, first) = seen.light(at);
        let longer = match first {
            true => LONGER,
            false => 0.0,
        };
        parts.shape(light(hub, at, longer, unit, (colour, edge)));
    }
    if let Some((radar, run)) = seen.sight {
        let look = (seen.hue, seen.flash);
        let middle = |down: f32| Vec2::new(place.x, place.min_y() + down * unit);
        match radar.target {
            RadarTarget::Cop => arrow(parts, (middle(ARROW_DOWN), ARROW), run.bearing, look, seen.moves),
            RadarTarget::Camera => {
                let at = hub + way(run.bearing) * (RADIUS - CAMERA_ARROW.0) * unit;
                arrow(parts, (at, CAMERA_ARROW.1), run.bearing, look, seen.moves);
                sign(parts, middle(CAMERA_SIGN.0), CAMERA_SIGN.1, seen.hue);
            }
        }
    }
}

/// The detector as a row of lights along the mirror's lower edge in `frame`.
fn row(parts: &mut Parts<'_>, frame: &HudBox, seen: &Seen) {
    let unit = parts.scale();
    lip(parts, mirror::lip(frame));
    let edge = parts.colour(keys::INK, EDGE.1);
    for at in lights() {
        let (colour, first) = seen.light(at);
        let (w, h) = mirror::light_size(first);
        let (middle, _) = mirror::light_place(frame, at / OPEN);
        let tall = |more: f32| Vec2::new(0.0, (h + more) * unit);
        let lit = Shape::new().at_depth(EDGE_Z).tile(middle, tall(EDGE.0), (w + EDGE.0) * unit, edge);
        parts.shape(lit.at_depth(LIGHT_Z).tile(middle, tall(0.0), w * unit, colour));
    }
    let Some((radar, run)) = seen.sight else { return };
    let (_, under) = mirror::light_place(frame, run.bearing / OPEN);
    let look = (seen.hue, seen.flash);
    match radar.target {
        RadarTarget::Cop => arrow(parts, (under, ROW_ARROW), run.bearing, look, seen.moves),
        RadarTarget::Camera => {
            let (size, side, apart) = ROW_CAMERA;
            // The arrowhead is on the sign's outer side, where it points.
            let beside = Vec2::new(apart.copysign(run.bearing) * unit, 0.0);
            sign(parts, under, side, seen.hue);
            arrow(parts, (under + beside, size), run.bearing, look, seen.moves);
        }
    }
}

/// The dark strip `at` the mirror's lower edge that the row stands on: it fades out past its ends and has a soft shadow under
/// it. It is as dark as the fan's band.
fn lip(parts: &mut Parts<'_>, at: Rect) {
    let unit = parts.scale();
    let ink = parts.colour(keys::INK, band_dark(parts));
    let shadow = parts.colour(keys::INK, band_dark(parts) * BAND_SHADOW.1);
    let end = LIP_END * unit;
    let beside = |x: f32| Rect::new(x, at.y, end, at.h);
    let under = Rect::new(at.x, at.max_y() + LIP_SHADOW * unit / 2.0, at.w, LIP_SHADOW * unit);
    let strip = Shape::new().upright().at_depth(BAND_Z).slab(at, ink);
    let ends = strip.across(beside(at.min_x() - end / 2.0), clear(ink), ink).across(
        beside(at.max_x() + end / 2.0),
        ink,
        clear(ink),
    );
    parts.shape(ends.down(under, shadow, clear(shadow)));
}

/// The sign of a camera round `middle`, `side` units wide, over a copy of itself in the dark.
fn sign(parts: &mut Parts<'_>, middle: Vec2, side: f32, hue: Rgba) {
    let unit = parts.scale();
    let side = side * unit;
    let at = Rect::new(middle.x, middle.y, side, side);
    let under = Rect { x: at.x + 0.8 * unit, y: at.y + 0.8 * unit, ..at };
    let ink = parts.colour(keys::INK, 0.8);
    parts.push(icon("speed-trap", under, ink, EDGE_Z));
    parts.push(icon("speed-trap", at, mix(hue, parts.colour(keys::TEXT, 1.0), 0.35), LIGHT_Z));
}

/// How dark what the lights stand on is: solid with high contrast.
fn band_dark(parts: &Parts<'_>) -> f32 {
    match parts.high_contrast() {
        true => 1.0,
        false => BAND_DARK,
    }
}

/// The dark band behind the lights round `hub`.
fn band(parts: &mut Parts<'_>, hub: Vec2) {
    let unit = parts.scale();
    let ink = parts.colour(keys::INK, band_dark(parts));
    let middle = hub.y + (BAND_BOX.1 / 2.0 - BAND_TOP) * unit;
    let rect = Rect::new(hub.x, middle, BAND_BOX.0 * unit, BAND_BOX.1 * unit);
    parts.shape(Shape::new().upright().at_depth(BAND_Z).texture(art::FAN, rect, ink));
}

/// How dark the band is at the place `u`, `v` of its picture ([`art::FAN`]), 0 to 1: full on the band, which has round
/// corners, and a faint shadow that goes on past it.
pub fn band_at(u: f32, v: f32) -> f32 {
    let at = Vec2::new((u - 0.5) * BAND_BOX.0, v * BAND_BOX.1 - BAND_TOP);
    let radius = at.length();
    let along = (at.x.atan2(-at.y).abs() - OPEN.to_radians()) * radius - BAND;
    let across = (radius - (RADIUS - LIGHT.1 / 2.0)).abs() - LIGHT.1 / 2.0 - BAND;
    let past = Vec2::new(along, across) + BAND_CORNER;
    let out = past.max(Vec2::ZERO).length() + past.max_element().min(0.0) - BAND_CORNER;
    let body = (0.5 - out).clamp(0.0, 1.0);
    let shadow = (1.0 - out / BAND_SHADOW.0).clamp(0.0, 1.0);
    body.max(BAND_SHADOW.1 * shadow * shadow)
}

/// The bearing of every light, degrees clockwise from straight ahead, left to right.
fn lights() -> impl Iterator<Item = f32> {
    (0..=2 * SIDE).map(|i| OPEN * (i as f32 / SIDE as f32 - 1.0))
}

/// One run of the lights for the target in sight.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    /// Where the target is, degrees clockwise from straight ahead.
    bearing: f32,
    /// How much of the fan is lit, 0 to 1.
    share: f32,
    /// How far the colour has gone to danger, 0 to 1.
    danger: f32,
}

impl Run {
    fn of(radar: RadarHud, beat: f32) -> Self {
        let range = radar.normalized_range();
        Self {
            // The feed's angle is positive to the left.
            bearing: (-radar.angle.to_degrees()).clamp(-OPEN, OPEN),
            share: (reveal(range, beat) / RUN).min(1.0),
            danger: ((FAR - range) / (FAR - NEAR)).clamp(0.0, 1.0),
        }
    }

    /// How bright the light at the bearing `at` is: the run goes out to both ends of the fan, and gets fainter on its way.
    fn light(self, at: f32) -> f32 {
        let end = OPEN.copysign(at - self.bearing);
        let away = ((at - self.bearing) / (end - self.bearing)).abs();
        let gone = match away.is_finite() {
            true => away.min(1.0),
            false => 0.0,
        };
        match gone <= self.share || self.starts_at(at) {
            true => 1.0 - (1.0 - FAR_END) * gone,
            false => 0.0,
        }
    }

    /// Whether the light at `at` is the one nearest to the target's bearing.
    fn starts_at(self, at: f32) -> bool {
        let step = OPEN / SIDE as f32;
        (at / step).round() == (self.bearing / step).round()
    }
}

/// The light at the bearing `at` on the circle round `hub`, `longer` inwards, over its dark edge.
fn light(hub: Vec2, at: f32, longer: f32, unit: f32, (colour, edge): (Rgba, Rgba)) -> Shape {
    let out = way(at);
    let long = LIGHT.1 + longer;
    let middle = hub + out * (RADIUS - long / 2.0) * unit;
    Shape::new()
        .at_depth(EDGE_Z)
        .tile(middle, out * (long + EDGE.0) * unit, (LIGHT.0 + EDGE.0) * unit, edge)
        .at_depth(LIGHT_Z)
        .tile(middle, out * long * unit, LIGHT.0 * unit, colour)
}

/// The arrowhead of `size` round `middle` that points at `bearing`, over a copy of itself in the dark. `flash` goes from 1 to 0 after
/// a click: a light behind the arrowhead, which is also larger then if it `moves`.
fn arrow(parts: &mut Parts<'_>, (middle, size): (Vec2, f32), bearing: f32, (hue, flash): (Rgba, f32), moves: bool) {
    let unit = parts.scale();
    let mut glow = hue;
    glow[3] = (f32::from(hue[3]) * 0.55 * flash).round() as u8;
    parts.shape(Shape::new().at_depth(EDGE_Z + 0.1).light(middle.into(), (1.5 * size * unit, 1.2 * size * unit), glow));
    let grown = match moves {
        true => 1.0 + 0.18 * flash,
        false => 1.0,
    };
    let dark = parts.colour(keys::INK, 0.7);
    let bright = mix(hue, parts.colour(keys::TEXT, 1.0), 0.12);
    let look = ((bright, dark), (LIGHT_Z, &parts.cx()));
    for image in map_arrow(middle, way(bearing), size * grown * unit, look.0, look.1) {
        parts.push(image);
    }
}

#[cfg(test)]
#[path = "radar_tests.rs"]
mod tests;

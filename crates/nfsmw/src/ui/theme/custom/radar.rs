//! The police detector (slot `PoliceRadar`; `docs/specs/custom-hud/radar.md`) at the top centre: a car's parking sensor turned
//! forward. The mark of the player's car is at the foot, and lights stand over it on up to four arcs. It says what the original's
//! detector says, and at the same moments: always while driving free and in the cool-down, and nothing in a chase. It looks
//! ahead only, 45 degrees to each side, as the original's.
//!
//! - **Where the cop is:** the lights stand at its bearing and slide with it.
//! - **How near it is:** one arc far off, and one more towards the car at each step ([`STEPS`]). An arc lands with a small jump.
//! - **Hot:** within the last step all four arcs are there, their lights stand close together and are at their brightest, and the
//!   police's blue is the danger colour. So the colour is never the only sign.
//! - **The rhythm:** each click of the detector (`hud/radar.rs`) sends a light down the arcs to the car, faster the nearer it is.
//! - **A speed camera:** the accent, which never turns to danger, and the sign of a camera in the place of the car's mark.
//! - **Nothing seen:** a faint mark and the faintest of outer arcs.
//!
//! The slot also has the rear-view mirror ([`super::mirror`]), as the original's detector is built into it. With the mirror
//! on the lights are one row along its lower edge, and a nearer cop has more of them ([`row`]).

use blackbox_ui::{Component, DrawList, LayoutCx, Rect};
use glam::Vec2;

use super::art;
use super::dial::{arc as band, way};
use super::feed::{CustomFeed, CustomFeedCell};
use super::layout::{Anchor, HudBox};
use super::map::draw::arrow as map_arrow;
use super::memory::{Frame, Mark};
use super::mirror;
use super::mode::HudMode;
use super::notify::icon::icon;
use super::parts::{Drawn, Parts};
use super::pursuit::end_card::end_kind;
use super::shape::{Rgba, Shape, ease_back, mix};
use super::tokens::{Motion, keys, ramp};
use crate::hud::{HudState, RadarHud, RadarTarget};
use crate::ui::theme::original::{FengSubtree, FrameCell};

/// Its box at scale 1, and how far under its top the middle of the arcs is, where the car's mark stands.
const SIZE: (f32, f32) = (62.0, 47.0);
const HUB: f32 = 41.0;
/// How far the detector sees to each side, in degrees.
const OPEN: f32 = 45.0;
/// The arcs from the outer one in: the radius of each one's middle and how many lights it has.
const ARCS: [(f32, u8); 4] = [(37.0, 7), (29.5, 6), (22.0, 5), (14.5, 4)];
/// The shares of the range within which the second, the third and the last arc come: 200, 125 and 65 metres.
const STEPS: [f32; 3] = [0.67, 0.42, 0.22];
/// A light: its width, its length, how far it leans over from its arc's radius in degrees, and the distance from one to the next
/// along the arc.
const LIGHT: (f32, f32) = (2.3, 5.2);
const LEAN: f32 = 24.0;
const APART: f32 = 3.9;
/// The same width when it is hot: hardly a gap is left.
const HOT_WIDTH: f32 = 3.3;
/// How bright a light is: at the end of its arc, and in the middle of it until it is hot.
const LAST: f32 = 0.85;
const CALM: f32 = 0.95;
/// How much white a cop's lights have until they are hot, and how much of the click's own colour they take as it passes.
const CALM_WHITE: f32 = 0.08;
const CLICK: f32 = 0.55;
/// How much of the grey in the danger colour goes when it is hot: small lights need a fuller red than a plate.
const GREY: f32 = 0.6;
/// The dark band the lights of an arc stand on, which keeps them readable on a bright sky: how far it goes past them, and how
/// dark it is.
const BAND: (f32, f32) = (0.7, 0.65);
/// The same round the lights in the mirror's edge.
const EDGE: (f32, f32) = (1.5, 0.55);
/// The outer arc where nothing is lit, and the car's mark with nothing in sight.
const FAINT: f32 = 0.16;
const FAINT_MARK: f32 = 0.42;
/// The car's mark and the sign of a camera.
const CAR: f32 = 8.5;
const SIGN: f32 = 11.0;
/// How far out an arc starts before it lands, and how long that takes.
const JUMP: f32 = 6.0;
const LAND: f32 = 0.22;
/// How long the light of a click takes from the outer arc to the car, at most, and as a share of the time to the next one.
const DOWN: f32 = 0.34;
const DOWN_SHARE: f32 = 0.7;
/// In the mirror's edge: the lights to each side of the middle one, how many degrees the lit ones reach to each side of the
/// bearing with each arc, and the size of the arrowhead, of a camera's and of its sign, and how far those two are apart.
const SIDE: usize = 11;
const ROW_REACH: [f32; 4] = [4.0, 8.0, 13.0, 19.0];
const ROW_OFF: f32 = 0.18;
const ROW_ARROW: f32 = 10.0;
const ROW_CAMERA: (f32, f32, f32) = (7.0, 10.0, 10.5);
/// How dark the strip under the row is, and its depth: behind the mirror's glass.
const LIP_DARK: f32 = 0.8;
const LIP_Z: f32 = 54.9;
/// The depths: over the on-screen map, under the calls.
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
            Self::Idle | Self::Seen => 1.0,
        }
    }
}

/// How many arcs a target at the share `range` of the detector's range has, 1 to 4. The last one is hot.
fn arcs(range: f32) -> u8 {
    1 + STEPS.iter().filter(|step| range <= **step).count() as u8
}

/// How many arcs the detector shows for `hud`; `None` while it sees nothing.
pub fn arcs_of(hud: &HudState) -> Option<u8> {
    let seen = hud.radar.filter(|_| Detector::of(hud) == Detector::Seen);
    seen.map(|radar| arcs(radar.normalized_range()))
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
    /// The detector places itself in the HUD's frame, not in `bounds`.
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

/// How strong the detector is `now`: it goes over from what it did before.
fn strength(mark: Option<Mark<Detector>>, now: f32, motion: &Motion) -> f32 {
    let Some(mark) = mark else { return 0.0 };
    let from = mark.previous.map_or(0.0, Detector::opacity);
    from + (mark.value.opacity() - from) * ramp(now - mark.since, motion.fade_out)
}

/// What the detector has in sight.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sight {
    camera: bool,
    /// Where the target is, degrees clockwise from straight ahead.
    bearing: f32,
    arcs: u8,
    /// How many arcs there were before, and how long ago that changed.
    before: u8,
    changed: f32,
    /// How far the light of the last click has come, from 0 at the outer arc to 1 at the car; `None` between two of them.
    pulse: Option<f32>,
}

impl Sight {
    fn of(radar: RadarHud, beat: f32, mark: Option<Mark<u8>>, now: f32) -> Self {
        let range = radar.normalized_range();
        let arcs = arcs(range);
        // A click comes every one and a half times the range, a tenth of it at least (`hud/radar.rs`).
        let pulse = beat / DOWN.min(DOWN_SHARE * 1.5 * range.max(0.1));
        let mark = mark.filter(|mark| mark.value == arcs);
        Self {
            camera: radar.target == RadarTarget::Camera,
            // The feed's angle is positive to the left.
            bearing: (-radar.angle.to_degrees()).clamp(-OPEN, OPEN),
            arcs,
            before: mark.and_then(|mark| mark.previous).unwrap_or(0),
            changed: mark.map_or(0.0, |mark| now - mark.since),
            pulse: Some(pulse).filter(|pulse| *pulse < 1.0),
        }
    }

    /// Nothing but a cop is ever hot.
    fn hot(self) -> bool {
        !self.camera && usize::from(self.arcs) == ARCS.len()
    }

    /// How much of arc `i` is there, and how far it has landed, each 0 to 1.
    fn arc(self, i: usize) -> (f32, f32) {
        let (now, before) = (i < usize::from(self.arcs), i < usize::from(self.before));
        match (now, before) {
            (true, true) => (1.0, 1.0),
            (true, false) => (ramp(self.changed, 0.4 * LAND), ease_back(self.changed, LAND)),
            (false, true) => (1.0 - ramp(self.changed, 0.6 * LAND), 1.0),
            (false, false) => (0.0, 1.0),
        }
    }

    /// The light of a click on arc `i`, 0 to 1: it comes to the arcs one after the other.
    fn flash(self, i: usize) -> f32 {
        let at = (i as f32 + 0.5) / ARCS.len() as f32;
        self.pulse.map_or(0.0, |pulse| (1.0 - 3.2 * (pulse - at).abs()).max(0.0))
    }
}

/// The detector of the frame.
fn draw(feed: &CustomFeed, frame: &Frame, cx: &LayoutCx<'_>) -> Drawn {
    let motion = Motion::for_settings(&feed.settings);
    let strength = strength(frame.marks.radar, frame.now, &motion);
    if strength <= 0.0 || frame.mode() == HudMode::Hidden {
        return Drawn::default();
    }
    let mut parts = Parts::new(cx, feed.frame(), &feed.settings);
    parts.fade(strength);
    let sight = feed.hud.radar.filter(|_| Detector::of(&feed.hud) == Detector::Seen);
    let sight = sight.map(|radar| Sight::of(radar, feed.radar_beat, frame.marks.radar_arcs, frame.now));
    let hue = parts.colour(sight.map_or(keys::TEXT, hue), 1.0);
    let hue = match sight.is_some_and(Sight::hot) {
        true => fuller(hue),
        false => hue,
    };
    match feed.mirror {
        true => row(&mut parts, &feed.frame(), sight, hue, motion.pulse_moves),
        false => sensor(&mut parts, sight, hue, motion.pulse_moves),
    }
    parts.finish()
}

fn hue(sight: Sight) -> &'static str {
    match (sight.camera, sight.hot()) {
        (true, _) => keys::ACCENT,
        (false, true) => keys::DANGER,
        (false, false) => keys::POLICE,
    }
}

/// `hue` with [`GREY`] of its grey taken out, as bright as before. A colour without any, like the danger colour of the palettes
/// for colour vision, stays what it is.
fn fuller(hue: Rgba) -> Rgba {
    let [r, g, b, a] = hue.map(f32::from);
    let most = r.max(g).max(b);
    let grey = GREY * r.min(g).min(b);
    let full = |v: f32| ((v - grey) * most / (most - grey).max(1.0)).round() as u8;
    [full(r), full(g), full(b), a as u8]
}

/// The light of a click. White on red is pink: on hot lights it is a warm one.
fn click(parts: &Parts<'_>, sight: Sight) -> Rgba {
    let bright = parts.colour(keys::TEXT, 1.0);
    match sight.hot() {
        true => mix(bright, parts.colour(keys::ACCENT, 1.0), 0.6),
        false => bright,
    }
}

/// The detector at the top of the screen. An arc jumps into its place only if it `moves`.
fn sensor(parts: &mut Parts<'_>, sight: Option<Sight>, hue: Rgba, moves: bool) {
    let place = parts.place(Anchor::TopCentre, (0.0, 0.0), SIZE);
    let unit = parts.scale();
    let hub = Vec2::new(place.x, place.min_y() + HUB * unit);
    backdrop(parts, (hub, unit));
    let Some(sight) = sight else {
        let pale = parts.colour(keys::TEXT, FAINT_MARK);
        car(parts, hub, pale, FAINT_MARK);
        return;
    };
    let bright = parts.colour(keys::TEXT, 1.0);
    let click = click(parts, sight);
    let resting = match sight.camera || sight.hot() {
        true => hue,
        false => mix(hue, bright, CALM_WHITE),
    };
    for (i, (radius, count)) in ARCS.into_iter().enumerate() {
        let (there, landed) = sight.arc(i);
        if there <= 0.0 {
            continue;
        }
        let out = match moves {
            true => JUMP * (1.0 - landed),
            false => 0.0,
        };
        let lit = mix(resting, click, CLICK * sight.flash(i));
        let shine = match sight.hot() {
            true => 1.0,
            false => CALM + (1.0 - CALM) * sight.flash(i),
        };
        let width = match sight.hot() {
            true => HOT_WIDTH,
            false => LIGHT.0,
        };
        arc(parts, (hub, unit), (sight.bearing, radius + out, count), width, (lit, shine * there));
    }
    match sight.camera {
        true => sign(parts, hub, SIGN, hue),
        false => car(parts, hub, bright, 1.0),
    }
}

/// What is always there: the faint outer arc, from one end of what the detector sees to the other.
fn backdrop(parts: &mut Parts<'_>, at: (Vec2, f32)) {
    let (radius, _) = ARCS[0];
    let faint = parts.colour(keys::TEXT, FAINT);
    let step = (APART / radius).to_degrees();
    let count = (OPEN / step) as i32;
    let arc = Shape::new().at_depth(EDGE_Z + 0.1);
    parts.shape((-count..=count).fold(arc, |arc, i| slash(arc, at, (i as f32 * step, radius), LIGHT, faint)));
}

/// The `count` lights of one arc round `bearing`, `radius` from the hub, on their dark band. They get fainter to its ends.
fn arc(
    parts: &mut Parts<'_>,
    (hub, unit): (Vec2, f32),
    (bearing, radius, count): (f32, f32, u8),
    width: f32,
    (hue, shine): (Rgba, f32),
) {
    let step = (APART / radius).to_degrees();
    let middle = f32::from(count - 1) / 2.0;
    let past = ((width / 2.0 + BAND.0) / radius).to_degrees();
    let half = middle * step + past;
    let dark = (parts.colour(keys::INK, BAND.1 * shine), EDGE_Z);
    if let Some(band) =
        band(hub, radius * unit, (bearing - half, bearing + half), (LIGHT.1 + 2.0 * BAND.0) * unit, dark)
    {
        parts.push(band);
    }
    let mut light = Shape::new().at_depth(LIGHT_Z);
    for i in 0..count {
        let from = f32::from(i) - middle;
        let faded = 1.0 - (1.0 - LAST) * (from / middle).abs();
        let mut colour = hue;
        colour[3] = (f32::from(hue[3]) * shine * faded).round() as u8;
        let place = (bearing + from * step, radius);
        light = slash(light, (hub, unit), place, (width, LIGHT.1), colour);
    }
    parts.shape(light);
}

/// Adds one light to `shape`, `radius` from the hub at `bearing`, leaning over as the HUD's own bars do.
fn slash(
    shape: Shape,
    (hub, unit): (Vec2, f32),
    (bearing, radius): (f32, f32),
    (width, length): (f32, f32),
    colour: Rgba,
) -> Shape {
    shape.tile(hub + way(bearing) * radius * unit, way(bearing + LEAN) * length * unit, width * unit, colour)
}

/// The mark of the player's car on the `hub`, over its dark edge.
fn car(parts: &mut Parts<'_>, hub: Vec2, colour: Rgba, strength: f32) {
    let dark = parts.colour(keys::INK, 0.7 * strength);
    let size = CAR * parts.scale();
    for image in map_arrow(hub, Vec2::NEG_Y, size, (colour, dark), (LIGHT_Z, &parts.cx())) {
        parts.push(image);
    }
}

/// The detector as a row of lights along the mirror's lower edge in `frame`: those round the target's bearing are lit, more
/// of them the nearer it is.
fn row(parts: &mut Parts<'_>, frame: &HudBox, sight: Option<Sight>, hue: Rgba, moves: bool) {
    let unit = parts.scale();
    lip(parts, mirror::lip_picture(frame));
    let (edge, off) = (parts.colour(keys::INK, EDGE.1), parts.colour(keys::TEXT, ROW_OFF));
    let click = sight.map_or(off, |sight| click(parts, sight));
    let flash = sight.and_then(|sight| sight.pulse).map_or(0.0, |pulse| 1.0 - pulse);
    let lit = mix(hue, click, 0.5 * flash);
    for at in lights() {
        let level = sight.map_or(0.0, |sight| row_light(sight, at));
        let (w, h) = mirror::light_size(level > 0.5 && sight.is_some_and(Sight::hot));
        let (middle, _) = mirror::light_place(frame, at / OPEN);
        let tall = |more: f32| Vec2::new(0.0, (h + more) * unit);
        let place = Shape::new().at_depth(EDGE_Z).tile(middle, tall(EDGE.0), (w + EDGE.0) * unit, edge);
        parts.shape(place.at_depth(LIGHT_Z).tile(middle, tall(0.0), w * unit, mix(off, lit, level)));
    }
    let Some(sight) = sight else { return };
    let (_, under) = mirror::light_place(frame, sight.bearing / OPEN);
    let look = (hue, flash);
    if !sight.camera {
        return arrow(parts, (under, ROW_ARROW), sight.bearing, look, moves);
    }
    let (size, side, apart) = ROW_CAMERA;
    // The arrowhead is on the sign's outer side, where it points.
    let beside = Vec2::new(apart.copysign(sight.bearing) * unit, 0.0);
    sign(parts, under, side, hue);
    arrow(parts, (under + beside, size), sight.bearing, look, moves);
}

/// How bright the light of the row at the bearing `at` is, 0 to 1. One at the edge of the lit ones is partly on, so they slide.
fn row_light(sight: Sight, at: f32) -> f32 {
    let step = OPEN / SIDE as f32;
    let reach = ROW_REACH[usize::from(sight.arcs.clamp(1, 4)) - 1];
    ((reach - (at - sight.bearing).abs()) / step + 0.5).clamp(0.0, 1.0)
}

/// The bearing of every light of the row, degrees clockwise from straight ahead, left to right.
fn lights() -> impl Iterator<Item = f32> {
    (0..=2 * SIDE).map(|i| OPEN * (i as f32 / SIDE as f32 - 1.0))
}

/// The dark strip the row stands on, whose picture goes `at`. It comes out from behind the mirror. It is solid with high
/// contrast.
fn lip(parts: &mut Parts<'_>, at: Rect) {
    let dark = match parts.high_contrast() {
        true => 1.0,
        false => LIP_DARK,
    };
    let ink = parts.colour(keys::INK, dark);
    parts.shape(Shape::new().upright().at_depth(LIP_Z).texture(art::MIRROR_LIP, at, ink));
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
    let look = ((hue, dark), (LIGHT_Z, &parts.cx()));
    for image in map_arrow(middle, way(bearing), size * grown * unit, look.0, look.1) {
        parts.push(image);
    }
}

#[cfg(test)]
#[path = "radar_tests.rs"]
mod tests;

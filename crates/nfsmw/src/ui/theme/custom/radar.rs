//! The Custom police detector. One bearing dial and two rows on each side, also below the mirror.
//! Police lights sweep outwards with the game's own reveal. Cameras have unbroken, steady lines.
//! See `docs/specs/custom-hud/radar.md`.

use blackbox_ui::{Component, DrawList, Image, LayoutCx, Rect};
use glam::Vec2;

use super::art;
use super::dial::{arc, way};
use super::feed::{CustomFeed, CustomFeedCell};
use super::layout::Anchor;
use super::memory::{Frame, Mark};
use super::mirror;
use super::mode::HudMode;
use super::parts::{Drawn, Parts};
use super::pursuit::end_card::end_kind;
use super::shape::{Rgba, Shape, mix};
use super::tokens::{Motion, fade, keys, ramp};
use crate::hud::{HudState, RadarHud, RadarTarget};
use crate::ui::theme::original::{FengSubtree, FrameCell};

/// Dimensions at HUD scale 1, in the 480-unit canvas.
const HEIGHT: f32 = 22.0;
/// Enlarge the dial and lights around their shared centre without moving the mirror or race calls.
const DETECTOR_SCALE: f32 = 1.18;
const GAP: f32 = 9.8;
const PITCH: f32 = 4.3;
const LIGHT_Z: f32 = 53.0;
const EDGE_Z: f32 = 53.5;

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
        (Detector::Idle | Detector::Seen, false) => HEIGHT,
    }
}

/// How strong the detector is `now`: it goes over from what it did before.
fn strength(mark: Option<Mark<Detector>>, now: f32, motion: &Motion) -> f32 {
    let Some(mark) = mark else { return 0.0 };
    let from = mark.previous.map_or(0.0, Detector::opacity);
    from + (mark.value.opacity() - from) * ramp(now - mark.since, motion.fade_out)
}

/// The span grows from four to eight lamp pitches on either side. Both targets use the same distance bands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Range {
    Far,
    Close,
    VeryClose,
}

impl Range {
    fn of(distance: f32) -> Self {
        match distance {
            d if d <= 65.0 => Self::VeryClose,
            d if d <= 200.0 => Self::Close,
            _ => Self::Far,
        }
    }

    fn columns(self) -> usize {
        match self {
            Self::Far => 4,
            Self::Close => 6,
            Self::VeryClose => 8,
        }
    }

    fn rows(self, base: Rgba, text: Rgba) -> [Rgba; 2] {
        let (upper, lower) = match self {
            Self::Far => (0.51, 0.14),
            Self::Close => (0.65, 0.14),
            Self::VeryClose => (0.91, 0.32),
        };
        [mix(base, text, upper), mix(base, text, lower)]
    }
}

fn draw(feed: &CustomFeed, frame: &Frame, cx: &LayoutCx<'_>) -> Drawn {
    let motion = Motion::for_settings(&feed.settings);
    let opacity = strength(frame.marks.radar, frame.now, &motion);
    if opacity <= 0.0 || frame.mode() == HudMode::Hidden {
        return Drawn::default();
    }
    let layout = feed.frame();
    let mut parts = Parts::new(cx, layout, &feed.settings);
    parts.fade(opacity);
    let top = match feed.mirror {
        true => mirror::glass(&layout).max_y() + 10.0 * layout.scale(),
        false => parts.place(Anchor::TopCentre, (0.0, 0.0), (0.0, HEIGHT)).y,
    };
    let centre = Vec2::new(layout.content().x, top);
    let seen = feed.hud.radar.filter(|_| Detector::of(&feed.hud) == Detector::Seen);
    match seen {
        Some(radar) => {
            let reveal = match motion.pulse_moves {
                true => feed.radar_reveal,
                false => 1.0,
            };
            signal(&mut parts, centre, radar, reveal);
        }
        None => {
            let alpha = match parts.high_contrast() {
                true => 0.62,
                false => 0.32,
            };
            let faint = parts.colour(keys::TEXT, alpha);
            dial(&mut parts, centre, faint, alpha);
        }
    }
    parts.finish()
}

fn signal(parts: &mut Parts<'_>, centre: Vec2, radar: RadarHud, reveal: f32) {
    let range = Range::of(radar.distance);
    let (key, white) = match radar.target {
        RadarTarget::Cop => (keys::POLICE, 0.78),
        RadarTarget::Camera => (keys::ACCENT, 0.25),
    };
    let base = parts.colour(key, 1.0);
    let text = parts.colour(keys::TEXT, 1.0);
    let rows = range.rows(base, text);
    let dial_colour = match radar.target {
        RadarTarget::Cop => rows[0],
        RadarTarget::Camera => rows[1],
    };
    dial(parts, centre, fade(dial_colour, 0.85), 1.0);
    pointer(parts, centre, -radar.angle.to_degrees(), mix(base, text, white));
    lights(parts, centre, radar.target, range, reveal, rows);
}

/// A tight edge follows each mark so the view between the lights stays clear.
fn edge(parts: &Parts<'_>) -> Rgba {
    let opacity = match parts.high_contrast() {
        true => 1.0,
        false => 0.78,
    };
    parts.colour(keys::INK, opacity)
}

/// The pointer pivots about the centre of this arc, just below the rows.
fn dial(parts: &mut Parts<'_>, centre: Vec2, tint: Rgba, opacity: f32) {
    let unit = parts.scale() * DETECTOR_SCALE;
    let pivot = centre + Vec2::Y * 4.0 * unit;
    for (width, colour, z) in [(1.48, fade(edge(parts), opacity), EDGE_Z), (0.78, tint, LIGHT_Z)] {
        if let Some(line) = arc(pivot, 7.55 * unit, (-82.0, 82.0), width * unit, (colour, z)) {
            parts.push(line);
        }
    }
}

fn pointer(parts: &mut Parts<'_>, centre: Vec2, angle: f32, tint: Rgba) {
    let unit = parts.scale() * DETECTOR_SCALE;
    let bearing = angle.clamp(-45.0, 45.0);
    let at = centre + (Vec2::Y * 4.0 + way(bearing) * 5.7) * unit;
    let shadow = edge(parts);
    for (grow, colour, z) in [(1.18, shadow, LIGHT_Z - 0.1), (1.0, tint, LIGHT_Z - 0.2)] {
        let mut arrow = Image::raw(art::CHEVRON).with_tint(colour).with_z(z).with_rotation(bearing.to_radians());
        arrow.layout(&parts.cx(), Rect::new(at.x, at.y, 6.1 * unit * grow, 7.7 * unit * grow));
        parts.push(arrow);
    }
}

/// A camera holds two unbroken lines. A police sweep runs out from the centre, with a shorter lower row.
/// Within 65 m the outer lights stay dimly lit between sweeps.
fn lights(parts: &mut Parts<'_>, centre: Vec2, target: RadarTarget, range: Range, reveal: f32, rows: [Rgba; 2]) {
    let unit = parts.scale() * DETECTOR_SCALE;
    let columns = range.columns();
    let near = range == Range::VeryClose;
    let ink = edge(parts);
    let mut edges = Shape::new().upright().at_depth(EDGE_Z);
    let mut lit = Shape::new().upright().at_depth(LIGHT_Z);
    for (row, tint) in rows.into_iter().enumerate() {
        let (texture, count, pitch, width, height) = match (target, near) {
            (RadarTarget::Cop, false) => (art::RADAR_LAMP, columns - row, PITCH, 3.2, 2.4),
            (RadarTarget::Cop, true) => (art::RADAR_LAMP, columns - row, PITCH, 3.65, 2.8),
            (RadarTarget::Camera, _) => {
                let span = columns as f32 * PITCH;
                let height = match near {
                    true => [2.65, 2.05],
                    false => [2.2, 1.6],
                };
                (art::RADAR_STRIP, 1, span, span - 1.3, height[row])
            }
        };
        for i in 0..count {
            let edge = reveal * columns as f32 - (i as f32 + 0.5);
            let colour = match target {
                RadarTarget::Camera => tint,
                RadarTarget::Cop if edge < 0.0 && !near => continue,
                RadarTarget::Cop if edge < 0.0 => fade(tint, 0.60),
                RadarTarget::Cop if edge < 1.0 && reveal < 0.99 => mix(tint, parts.colour(keys::TEXT, 1.0), 0.78),
                RadarTarget::Cop => tint,
            };
            let x = GAP + (i as f32 + 0.5) * pitch;
            let y = [-1.75, 1.75][row];
            for sign in [-1.0, 1.0] {
                let pos = centre + Vec2::new(sign * x, y) * unit;
                let lamp = Rect::new(pos.x, pos.y, width * unit, height * unit);
                let shadow = Rect::new(pos.x, pos.y + 0.08 * unit, lamp.w + 0.7 * unit, lamp.h + 0.7 * unit);
                edges = edges.texture(texture, shadow, ink);
                lit = lit.texture(texture, lamp, colour);
            }
        }
    }
    parts.shape(edges);
    parts.shape(lit);
}

#[cfg(test)]
#[path = "radar_tests.rs"]
mod tests;

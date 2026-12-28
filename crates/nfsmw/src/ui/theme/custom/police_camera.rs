//! The police camera (`docs/specs/custom-hud/police-camera.md`), slot `BustedOverlay`: the arrest, and the few other scenes
//! the original shows through a patrol car's camera, as that camera's picture. It says what the original's
//! `BUSTED_OVERLAY.fng` says, in the same time:
//!
//! ```text
//! ⌜ ● REC                    ROCKPORT POLICE ⌝
//!                               VID CAM 01
//! ⌞                                          ⌟
//! ▟ BUSTED ▛ SUSPECT APPREHENDED FOR EXCESSIVE SPEEDING - ...
//! ```
//!
//! The picture darkens softly towards its edges, a faint band of the recording rolls down it, and the news line crawls
//! along the foot over the whole width of the window. An arrest has the word BUSTED before the line, on a tile the line
//! passes behind. The scene's camera flash lights the frame.
//!
//! The scene decides when it is up and when it flashes; [`memory`] keeps what one showing needs from frame to frame. It is
//! drawn while the rest of the HUD is hidden (`hud/plugin.rs`), and at full strength whatever the HUD's opacity is. With
//! motion reduction the line stands still, whole, and the flash is a faint one.

pub mod memory;

use blackbox_ui::{Component, DEFAULT_Z, DrawList, LayoutCx, Rect};
use glam::Vec2;

use super::art;
use super::feed::{CustomFeed, CustomFeedCell};
use super::layout::{Anchor, window};
use super::parts::{Drawn, Parts, centred, edges, left, right};
use super::shape::{Shape, clear};
use super::text::Label;
use super::tokens::{Motion, keys, ramp};
use crate::hud::{LABEL_BUSTED, game_word};
use crate::settings::hud::HudSettings;
use memory::Shot;

/// `REC`, and the camera's two lines.
const LABEL_REC: u32 = 0xB41A_227F;
const LABEL_CAMERA: u32 = 0x9263_3CB9;
/// How dark the picture is at its edges and all over, and how far in the edges reach, as shares of the window.
const EDGE: f32 = 0.62;
const VEIL: f32 = 0.10;
const REACH: (f32, f32) = (0.24, 0.34);
/// The recording's grain: its share, and how often it changes, a second.
const GRAIN: f32 = 0.10;
const GRAIN_HZ: f32 = 14.0;
/// The band that rolls down the picture and the thin line ahead of it: how long each takes, seconds, as the original's.
const BAND_S: f32 = 5.2;
const LINE_S: f32 = 5.6;
const BAND: (f32, f32) = (46.0, 0.055);
/// The corner marks at scale 1: how long an arm is, and its width.
const CORNER: f32 = 22.0;
const CORNER_WIDTH: f32 = 1.5;
/// The words' sizes at scale 1 and the room between them and the corner marks.
const REC_SIZE: f32 = 17.0;
const SMALL_SIZE: f32 = 12.0;
const PAD: f32 = 9.0;
const ROW: f32 = 18.0;
/// The light of the recording: how long its blink takes and the share of it that is lit, as the original's.
const BLINK_S: f32 = 1.2;
const LIT: f32 = 0.55;
/// The news line at scale 1: its height, how far its foot is over the safe area's, its text, and how long the text takes
/// from the right edge to off the left one, seconds.
const NEWS: f32 = 25.0;
const NEWS_UP: f32 = 13.0;
const NEWS_SIZE: f32 = 14.5;
const NEWS_S: f32 = 9.6;
/// The word before it: its size, the room at its right, and its depth, over the text that passes behind.
const TILE_SIZE: f32 = 20.0;
const TILE_PAD: f32 = 13.0;
const TILE_Z: f32 = DEFAULT_Z * 0.5;
/// The depth of the word on it.
const WORD_Z: f32 = DEFAULT_Z * 0.4;
/// The depth of the flash, over everything. A node at a depth of zero or below is never drawn.
const FLASH_Z: f32 = DEFAULT_Z * 0.1;
/// The camera flash, seconds: up, held, gone, as the original's; and its strength, and with motion reduction.
const FLASH: (f32, f32, f32) = (0.06, 0.08, 0.24);
const FLASH_SHARE: f32 = 0.9;
const FLASH_REDUCED: f32 = 0.25;

/// The Custom `BustedOverlay` component.
pub struct PoliceCamera {
    feed: CustomFeedCell,
    drawn: Drawn,
}

impl PoliceCamera {
    pub fn new(feed: CustomFeedCell) -> Self {
        Self { feed, drawn: Drawn::default() }
    }
}

impl Component for PoliceCamera {
    /// The picture fills the window and its words stand in the HUD's frame, not in `bounds`.
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        let feed = self.feed.get();
        self.drawn = match self.feed.camera().step(&feed.hud, feed.elapsed_s) {
            Some(shot) => draw(&feed, &shot, cx),
            None => Drawn::default(),
        };
    }

    fn build(&self, out: &mut DrawList) {
        self.drawn.build(out);
    }
}

/// The camera's picture of one frame, back to front.
fn draw(feed: &CustomFeed, shot: &Shot, cx: &LayoutCx<'_>) -> Drawn {
    let settings = HudSettings { opacity: 1.0, ..feed.settings };
    let motion = Motion::for_settings(&settings);
    let mut parts = Parts::new(cx, feed.frame().with_top_clearance(0.0).with_shown(1.0), &settings);
    let whole = window(feed.screen);
    parts.fade(ramp(shot.age, 2.0 * motion.fade_in));
    picture(&mut parts, whole, shot.age, motion.pulse_moves);
    corners(&mut parts);
    words(&mut parts, shot.age, motion.pulse_moves);
    news(&mut parts, whole, shot, &motion);
    parts.fade(1.0);
    if let Some(share) = shot.flash.map(|age| flash(age, &motion)).filter(|&share| share > 0.0) {
        let white = parts.colour(keys::TEXT, share);
        parts.shape(Shape::new().upright().at_depth(FLASH_Z).blend(whole, [white; 4]));
    }
    parts.finish()
}

/// Adds the camera's look over the `whole` window: the soft dark edges, the grain and the rolling band.
fn picture(parts: &mut Parts<'_>, whole: Rect, age: f32, moves: bool) {
    let (veil, dark) = (parts.colour(keys::INK, VEIL), parts.colour(keys::INK, EDGE));
    let none = clear(dark);
    let (w, h) = (whole.w * REACH.0, whole.h * REACH.1);
    let (x0, y0, x1, y1) = (whole.min_x(), whole.min_y(), whole.max_x(), whole.max_y());
    let shade = Shape::new()
        .upright()
        .blend(whole, [veil; 4])
        .down(edges(x0, y0, x1, y0 + h), dark, none)
        .down(edges(x0, y1 - h, x1, y1), none, dark)
        .across(edges(x0, y0, x0 + w, y1), dark, none)
        .across(edges(x1 - w, y0, x1, y1), none, dark);
    parts.shape(shade);
    // The grain is the same picture of grit, taken from another place many times a second.
    let step = match moves {
        true => (age * GRAIN_HZ).floor(),
        false => 0.0,
    };
    let from = Vec2::new((step * 0.618).fract(), (step * 0.367).fract()) * 0.3;
    let uv = [from.x, from.y, from.x + 0.7, from.y + 0.7];
    let grain = parts.colour(keys::TEXT, GRAIN);
    parts.shape(Shape::new().upright().part_of(art::GRIT, whole, uv, [grain; 4]));
    if !moves {
        return;
    }
    let at = |period: f32, height: f32| y0 - height + (whole.h + 2.0 * height) * (age / period).fract();
    let (light, height) = (parts.colour(keys::TEXT, BAND.1), BAND.0);
    let (band, line) = (at(BAND_S, height), at(LINE_S, height));
    let roll = Shape::new().upright().down(edges(x0, band - height, x1, band), clear(light), light).down(
        edges(x0, line, x1, line + 1.0),
        light,
        light,
    );
    parts.shape(roll);
}

/// Adds the marks in the corners of the frame's safe area.
fn corners(parts: &mut Parts<'_>) {
    let arm = CORNER * parts.scale();
    let anchors = [
        (Anchor::TopLeft, 1.0, 1.0),
        (Anchor::TopRight, -1.0, 1.0),
        (Anchor::BottomLeft, 1.0, -1.0),
        (Anchor::BottomRight, -1.0, -1.0),
    ];
    for (anchor, right, down) in anchors {
        // The lower ones stand over the news line.
        let lift = match down < 0.0 {
            true => -(NEWS + NEWS_UP + PAD),
            false => 0.0,
        };
        let at = parts.place(anchor, (0.0, lift), (0.0, 0.0));
        let corner = Vec2::new(at.x, at.y);
        let points = vec![corner + Vec2::new(0.0, down * arm), corner, corner + Vec2::new(right * arm, 0.0)];
        parts.dim(0.75, |parts| parts.stroke(points, CORNER_WIDTH, keys::TEXT));
    }
}

/// Adds the recording's light and word at the top left, and the camera's name at the top right.
fn words(parts: &mut Parts<'_>, age: f32, moves: bool) {
    let s = parts.scale();
    let lit = match !moves || (age / BLINK_S).fract() < LIT {
        true => 1.0,
        false => 0.18,
    };
    let row = parts.place(Anchor::TopLeft, (PAD, PAD), (120.0, ROW));
    let dot = Rect::new(row.min_x() + 5.5 * s, row.y, 10.0 * s, 10.0 * s);
    let (red, glow) = (parts.colour(keys::DANGER, lit), parts.colour(keys::DANGER, 0.55 * lit));
    parts.shape(Shape::new().upright().light((dot.x, dot.y), (17.0 * s, 17.0 * s), glow).texture(art::DISC, dot, red));
    let rec = Label::stencil(game_word(LABEL_REC, "REC").to_uppercase(), REC_SIZE).justify(left());
    parts.bare(rec, edges(dot.max_x() + 6.0 * s, row.min_y(), row.max_x(), row.max_y()));
    let camera = game_word(LABEL_CAMERA, "ROCKPORT POLICE\nVID CAM 01");
    for (i, line) in camera.split(['\n', '^']).map(str::trim).filter(|line| !line.is_empty()).enumerate() {
        let cell = parts.place(Anchor::TopRight, (-PAD, PAD + i as f32 * 0.86 * ROW), (260.0, ROW));
        let label = match i {
            0 => Label::display(line.to_uppercase(), REC_SIZE),
            _ => Label::heading(line.to_uppercase(), SMALL_SIZE).colour(keys::TEXT),
        };
        parts.bare(label.justify(right()), cell);
    }
}

/// Where the news line's text starts `age` seconds after it came up, for a text `width` wide: in at the right edge of
/// `whole`, out at the left, over and over.
fn crawl(whole: Rect, width: f32, age: f32) -> f32 {
    whole.max_x() - (whole.w + width) * (age / NEWS_S).fract()
}

/// Adds the news line along the foot, over the whole width, with the word BUSTED before it for an arrest.
fn news(parts: &mut Parts<'_>, whole: Rect, shot: &Shot, motion: &Motion) {
    if shot.line.is_none() && !shot.arrest {
        return;
    }
    let s = parts.scale();
    let foot = parts.place(Anchor::BottomLeft, (0.0, -NEWS_UP), (0.0, NEWS));
    // It opens from the middle of its height.
    let open = 0.25 + 0.75 * ramp(shot.age, 2.0 * motion.fade_in);
    let strip = Rect::new(whole.x, foot.y, whole.w, foot.h * open);
    let (ground, blue) = (parts.colour(keys::INK, 0.74), parts.colour(keys::POLICE, 1.0));
    let rule = edges(strip.min_x(), strip.min_y() - 1.6 * s, strip.max_x(), strip.min_y());
    parts.shape(Shape::new().upright().blend(strip, [ground; 4]).blend(rule, [blue; 4]));
    let mut start = foot.min_x();
    if shot.arrest {
        let word = Label::stencil(game_word(LABEL_BUSTED, "Busted").to_uppercase(), TILE_SIZE).justify(centred());
        let width = parts.width(&word);
        let text = edges(start, foot.min_y(), start + width, foot.max_y());
        // From under the window's edge, so its lean shows at its right only.
        let tile = edges(whole.min_x() - foot.h, foot.min_y() - 1.6 * s, text.max_x() + TILE_PAD * s, foot.max_y());
        parts.tile_at(tile, keys::DANGER, TILE_Z);
        parts.text(word.z(WORD_Z), text);
        start = tile.max_x() + PAD * s;
    }
    let Some(line) = &shot.line else { return };
    let label = Label::display(line.to_uppercase(), NEWS_SIZE).justify(left());
    let row = |x: f32, width: f32| edges(x, foot.min_y(), x + width, foot.max_y());
    if motion.pulse_moves {
        let width = parts.width(&label);
        parts.text(label, row(crawl(whole, width, shot.age), width));
        return;
    }
    let room = foot.min_x().abs() - start;
    let label = parts.fitted(label, room);
    parts.text(label, row(start, room));
}

/// The flash's share of white, `age` seconds after the scene fired it.
fn flash(age: f32, motion: &Motion) -> f32 {
    let (up, held, gone) = FLASH;
    let level = match age < up {
        true => ramp(age, up),
        false => 1.0 - ramp(age - held, gone - held),
    };
    level
        * match motion.pulse_moves {
            true => FLASH_SHARE,
            false => FLASH_REDUCED,
        }
}

#[cfg(test)]
mod tests;

//! The Speedbreaker (`docs/specs/custom-hud/telemetry.md` section 6), slot `Speedbreaker`. While it runs, the HUD makes way
//! for one bar at the bottom centre, as in the original: its package fades every group of the HUD out in 600 ms while its own
//! bar comes in, and back when it ends.
//!
//! - **The way there and back** is one level, [`step`]: 0 the HUD, 1 the bar. It runs from where it is, so a tap turns it
//!   round half way and nothing jumps. The HUD's components draw at the rest of it (`HudBox::shown`).
//! - **The bar** drains to its left end. Its mark beats with the time, the end of the fill burns white, and the last
//!   [`LOW`] of it blinks in `danger`.
//! - It stands over the chase's meter and cooldown bar, which leave while it comes.

use blackbox_ui::{Component, DEFAULT_Z, DrawList, LayoutCx, Rect};

use super::feed::{CustomFeed, CustomFeedCell};
use super::layout::Anchor;
use super::notify::icon::icon;
use super::parts::{Drawn, Parts, edges, on};
use super::shape::{Shape, mix};
use super::tokens::{Motion, keys};

/// How long the HUD and the bar take to change places, seconds: the length of the package's scripts.
const FADE_S: f32 = 0.6;
/// The charge from which the original's bar blinks.
const LOW: f32 = 0.3;
/// The panel at scale 1: its size and how far up from the safe area's bottom it stands, clear of the chase's bars.
const SIZE: (f32, f32) = (286.0, 24.0);
const RAISE: f32 = 38.0;
/// The mark's tile and the mark on it.
const TILE: f32 = 32.0;
const SIGN: f32 = 16.0;
/// The bar: the room round it, its height, the parts it is divided in and the width of a division.
const PAD: f32 = 10.0;
const HEIGHT: f32 = 11.0;
const PARTS: usize = 4;
const DIVISION: f32 = 1.6;
/// The share of the empty bar, how much of the fill's end turns white, and how far its light reaches.
const EMPTY: f32 = 0.2;
const BURNING: f32 = 26.0;
const FLARE: f32 = 13.0;
/// The mark's beat and the blink of a low charge, seconds: the package's.
const BEAT_S: f32 = 0.36;
const BLINK_S: f32 = 0.32;

/// The level after `dt` seconds: towards the bar while the Speedbreaker is `active`, back towards the HUD when not.
pub fn step(level: f32, active: bool, dt: f32) -> f32 {
    let way = match active {
        true => 1.0,
        false => -1.0,
    };
    (level + way * dt.max(0.0) / FADE_S).clamp(0.0, 1.0)
}

/// The Custom `Speedbreaker` component.
pub struct SpeedbreakerBar {
    feed: CustomFeedCell,
    drawn: Drawn,
}

impl SpeedbreakerBar {
    pub fn new(feed: CustomFeedCell) -> Self {
        Self { feed, drawn: Drawn::default() }
    }
}

impl Component for SpeedbreakerBar {
    /// The bar places itself in the HUD's frame, not in `bounds`.
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        self.drawn = draw(&self.feed.get(), cx);
    }

    fn build(&self, out: &mut DrawList) {
        self.drawn.build(out);
    }
}

/// The bar of one frame of `feed`, at what the HUD has left to it.
fn draw(feed: &CustomFeed, cx: &LayoutCx<'_>) -> Drawn {
    let level = 1.0 - feed.shown;
    if level <= 0.0 || !feed.hud.visible {
        return Drawn::default();
    }
    let motion = Motion::for_settings(&feed.settings);
    let wave = |period: f32| match motion.pulse_moves {
        true => 0.5 + 0.5 * (feed.elapsed_s * std::f32::consts::TAU / period).sin(),
        false => 0.5,
    };
    let charge = feed.hud.speedbreaker.clamp(0.0, 1.0);
    let low = charge <= LOW;
    let key = match low {
        true => keys::DANGER,
        false => keys::SPEEDBREAKER,
    };
    let mut parts = Parts::new(cx, feed.frame().with_shown(level), &feed.settings);
    let s = parts.scale();
    let place = parts.place(Anchor::BottomCentre, (0.0, -RAISE), SIZE);
    parts.panel(place);
    let tile = edges(place.min_x(), place.min_y(), place.min_x() + TILE * s, place.max_y());
    parts.tile(tile, key);
    let side = SIGN * s * (1.0 + 0.12 * wave(BEAT_S));
    let ink = parts.colour(on(key), 1.0);
    parts.push(icon("timer", Rect::new(tile.x, tile.y, side, side), ink, DEFAULT_Z));

    let (left, right) = (tile.max_x() + PAD * s, place.max_x() - PAD * s);
    let half = HEIGHT * s / 2.0;
    let along = |from: f32, to: f32| edges(from, place.y - half, to, place.y + half);
    let white = parts.colour(keys::TEXT, 1.0);
    let dim = match low {
        true => 0.45 + 0.55 * wave(BLINK_S),
        false => 1.0,
    };
    let (body, empty) = (parts.colour(key, dim), parts.colour(keys::TEXT, EMPTY));
    let end = left + (right - left) * charge;
    let burning = (end - BURNING * s).max(left);
    let mut bar = Shape::new().slab(along(left, right), empty);
    if charge > 0.0 {
        bar = bar.slab(along(left, burning), body).shaded(along(burning, end), [body, mix(body, white, 0.85)]);
    }
    let division = parts.colour(keys::INK, 0.9);
    for i in 1..PARTS {
        let x = left + (right - left) * i as f32 / PARTS as f32;
        bar = bar.slab(Rect::new(x, place.y, DIVISION * s, HEIGHT * s), division);
    }
    parts.shape(bar);
    if charge > 0.0 {
        let flare = parts.colour(key, 0.8 * dim);
        parts.shape(Shape::new().light((end, place.y), (FLARE * s, FLARE * s), flare));
    }
    parts.finish()
}

#[cfg(test)]
#[path = "speedbreaker_tests.rs"]
mod tests;

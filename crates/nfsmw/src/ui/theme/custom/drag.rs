//! The drag strip's instruments (`docs/specs/custom-hud/drag.md`), slot `DragInstruments`: what a driver watches while
//! the car runs straight and only the shift counts, in one small column over the road ahead.
//!
//! ```text
//!        PERFECT SHIFT!        the call that rates the last shift
//!      ▮ ▮ ▮ ▮ ▮ ▮ ▮ ▮ ▮ ▮      the shift lights, closing in on the middle
//!       # ▬▬▬▬▬▬▬▬▬▬           the engine's heat, once it has any
//! ```
//!
//! - **Shift lights.** Five pairs of upright lamps fill from both ends to the middle as the revs climb to the next gear's
//!   window. The gearbox's own verdict colours all that are lit: white while it is early, blue for a good shift, green for
//!   a perfect one, when the middle pair closes the row, and blinking red past the red line. So the moment reads by how far the row has
//!   closed and by its colour, in the corner of the eye. The row comes with the GO: no shift counts before it, and the
//!   gauge marks the revs of the start.
//! - **Heat.** The engine heats up past the red line and is lost at the end of the bar. The bar shows only while there is
//!   heat, turns from amber to red half way, where the engine starts to be in danger, and pulses from there.
//! - **Call.** The game's own words for the last shift, for as long as the original shows them ([`calls`]).
//!
//! The revs, the gear, the nitrous and the speed are the gauge's (`cluster`), which is larger on the drag strip.

pub mod calls;

use blackbox_ui::{Component, DrawList, LayoutCx, Rect};
use blackbox_vehicle::drivetrain::{DragReadout, DragShift, DragWindow};

use super::art;
use super::feed::{CustomFeed, CustomFeedCell};
use super::layout::Anchor;
use super::memory::Frame;
use super::mode::HudMode;
use super::notify::icon::icon;
use super::parts::{Drawn, Parts, centred, edges};
use super::shape::{Shape, ease_back, mix};
use super::text::Label;
use super::tokens::{Motion, keys, ramp};
use crate::hud::Count;
use calls::{CALL_S, Call};

/// The lamps of the row and the pairs they light in.
const LAMPS: usize = 10;
const PAIRS: usize = LAMPS / 2;
/// How many pairs are lit when a shift starts to be good; the rest wait for the perfect one.
const GOOD_PAIRS: usize = 3;
/// How far under the good revs the first pair comes on, as a share of them.
const LEAD: f32 = 0.24;
/// The row at scale 1, from the middle of the screen: where its middle is, a lamp's size, the gap between two, and what the
/// lamps nearest the middle add to their height.
const ROW_AT: f32 = -52.0;
const LAMP: (f32, f32) = (13.0, 6.0);
const LAMP_GAP: f32 = 4.0;
const LAMP_GROWS: f32 = 1.3;
/// An unlit lamp's share of the near-black.
const UNLIT: f32 = 0.5;
/// The over-rev blink: a period and how much of it is lit, seconds, as the original's light has it.
const BLINK: (f32, f32) = (0.6, 0.32);
/// The heat bar at scale 1: its middle under the lamps, its size and its sign's; the heat it shows from, and the heat from
/// which the engine is in danger.
const HEAT_DOWN: f32 = 14.5;
const HEAT: (f32, f32) = (112.0, 4.0);
const HEAT_SIGN: f32 = 13.0;
const HEAT_FROM: f32 = 0.02;
const HEAT_DANGER: f32 = 0.5;
/// How long the heat bar takes to its full strength, as heat.
const HEAT_FADE: f32 = 0.05;
/// The danger's pulse, seconds.
const PULSE_S: f32 = 0.16;
/// The call at scale 1: its middle over the lamps, its box and its size.
const CALL_UP: f32 = 24.0;
const CALL_BOX: (f32, f32) = (300.0, 30.0);
const CALL_SIZE: f32 = 24.0;
/// The soft shade behind the lamps and behind the call, over a bright sky or a road sign: how far it reaches each way at
/// scale 1, and its share of the near-black.
const ROW_SHADE: (f32, f32) = (134.0, 26.0);
const CALL_SHADE: (f32, f32) = (134.0, 38.0);
const SHADE: f32 = 0.45;

/// The Custom `DragInstruments` component.
pub struct Instruments {
    feed: CustomFeedCell,
    drawn: Drawn,
}

impl Instruments {
    pub fn new(feed: CustomFeedCell) -> Self {
        Self { feed, drawn: Drawn::default() }
    }
}

impl Component for Instruments {
    /// The instruments place themselves in the HUD's frame, not in `bounds`.
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        let feed = self.feed.get();
        let frame = self.feed.memory().frame(&feed);
        self.drawn = match (feed.hud.drag, frame.mode()) {
            (true, HudMode::Racing | HudMode::RaceIntro) => draw(&feed, &frame, cx),
            _ => Drawn::default(),
        };
    }

    fn build(&self, out: &mut DrawList) {
        self.drawn.build(out);
    }
}

/// The colour a verdict has everywhere on the drag strip.
pub fn verdict_key(verdict: DragShift) -> &'static str {
    match verdict {
        DragShift::Early => keys::TEXT,
        DragShift::Good => keys::POLICE,
        DragShift::Perfect => keys::SUCCESS,
        DragShift::OverRev => keys::DANGER,
    }
}

/// How many pairs of lamps are lit at `rpm` for `window`: none far under it, [`GOOD_PAIRS`] as it starts to be good, all but
/// the middle one just before it is perfect, and all from there.
pub fn lit_pairs(rpm: f32, window: DragWindow) -> usize {
    if rpm >= window.perfect {
        return PAIRS;
    }
    let share = |from: f32, to: f32| ((rpm - from) / (to - from).max(1.0)).clamp(0.0, 1.0);
    if rpm >= window.good {
        let more = PAIRS - GOOD_PAIRS;
        return GOOD_PAIRS + ((share(window.good, window.perfect) * more as f32) as usize).min(more - 1);
    }
    let lead = share(window.good * (1.0 - LEAD), window.good);
    ((lead * GOOD_PAIRS as f32) as usize).min(GOOD_PAIRS - 1)
}

/// The lamps of the frame: how many pairs are lit and in which colour. None are while the gearbox judges no shift (on the
/// line, during a shift, in the top gear below the red line).
pub fn lamps(drag: DragReadout, rpm: f32, red_line: f32) -> (usize, DragShift) {
    let Some(verdict) = drag.potential else {
        // The top gear has no shift to wait for, but it over-revs like any other.
        let over = drag.window.is_none() && red_line > 0.0 && rpm > red_line;
        return (PAIRS * usize::from(over), DragShift::OverRev);
    };
    let pairs = match (verdict, drag.window) {
        (DragShift::OverRev | DragShift::Perfect, _) => PAIRS,
        (_, Some(window)) => lit_pairs(rpm, window).min(PAIRS - 1),
        (_, None) => 0,
    };
    (pairs, verdict)
}

/// Whether the over-rev blink is lit at `now`; always with motion reduction.
fn blink(now: f32, motion: &Motion) -> bool {
    !motion.pulse_moves || now.rem_euclid(BLINK.0) < BLINK.1
}

/// How much of the row shows, 0 to 1: it comes in with the GO of the countdown.
fn started(feed: &CustomFeed, frame: &Frame, motion: &Motion) -> f32 {
    let count = feed.hud.race.and_then(|race| race.count);
    match (count, frame.mode()) {
        (Some(Count::Go), _) => frame.marks.count.map_or(1.0, |mark| ramp(frame.age(mark.since), motion.fade_in)),
        (None, HudMode::Racing) => 1.0,
        _ => 0.0,
    }
}

/// The instruments of one `frame` of `feed`.
fn draw(feed: &CustomFeed, frame: &Frame, cx: &LayoutCx<'_>) -> Drawn {
    let motion = Motion::for_settings(&feed.settings);
    let mut parts = Parts::new(cx, feed.frame(), &feed.settings);
    let hud = &feed.hud;
    if let Some(drag) = hud.telemetry.drag {
        let (pairs, verdict) = lamps(drag, hud.rpm, hud.red_line);
        let dark = verdict == DragShift::OverRev && !blink(feed.elapsed_s, &motion);
        let started = started(feed, frame, &motion);
        if started > 0.0 {
            parts.dim(started, |parts| row(parts, pairs, verdict, dark));
        }
        heat(&mut parts, drag.heat, feed.elapsed_s, &motion);
    }
    // The original's drag package keeps its messages up through the Speedbreaker.
    let mut calls = Parts::new(cx, feed.frame().with_shown(1.0), &feed.settings);
    if let Some((call, age)) = frame.marks.calls.up(frame.now) {
        rate(&mut calls, call, age, &motion);
    }
    parts.finish().then(calls.finish())
}

/// Adds the soft shade round `at` that keeps light parts readable over a bright view, reaching `reach` units at scale 1.
fn shade(parts: &mut Parts<'_>, at: Rect, reach: (f32, f32)) {
    let s = parts.scale();
    let ink = parts.colour(keys::INK, SHADE);
    let whole = Rect { w: 2.0 * reach.0 * s, h: 2.0 * reach.1 * s, ..at };
    parts.shape(Shape::new().upright().texture(art::SHADE, whole, ink));
}

/// Adds the row with `pairs` lit in the colour of `verdict`, or none of them in the `dark` part of a blink.
fn row(parts: &mut Parts<'_>, pairs: usize, verdict: DragShift, dark: bool) {
    let s = parts.scale();
    let row = parts.place(Anchor::Centre, (0.0, ROW_AT), (LAMPS as f32 * (LAMP.0 + LAMP_GAP) - LAMP_GAP, LAMP.1));
    shade(parts, row, ROW_SHADE);
    let key = verdict_key(verdict);
    let (on, off, rim) = (parts.colour(key, 1.0), parts.colour(keys::INK, UNLIT), parts.colour(keys::TEXT, 0.16));
    let mut shape = Shape::new().upright();
    if pairs == PAIRS && !dark {
        let light = parts.colour(key, 0.5);
        shape = shape.light((row.x, row.y), (0.62 * row.w, 26.0 * s), light);
    }
    for i in 0..LAMPS {
        let pair = i.min(LAMPS - 1 - i);
        let inward = pair as f32 / (PAIRS - 1) as f32;
        let x = row.min_x() + (LAMP.0 / 2.0 + i as f32 * (LAMP.0 + LAMP_GAP)) * s;
        let lamp = Rect::new(x, row.y, LAMP.0 * s, LAMP.1 * (1.0 + (LAMP_GROWS - 1.0) * inward) * s);
        let edge = Rect { w: lamp.w + 1.6 * s, h: lamp.h + 1.6 * s, ..lamp };
        shape = shape.slab(edge, off).slab(lamp, if pair < pairs && !dark { on } else { rim });
    }
    parts.shape(shape);
}

/// Adds the engine's `heat` (0 to 1), when it has any.
fn heat(parts: &mut Parts<'_>, heat: f32, now: f32, motion: &Motion) {
    if heat.is_nan() || heat <= HEAT_FROM {
        return;
    }
    let s = parts.scale();
    let danger = heat >= HEAT_DANGER;
    let pulse = match danger && motion.pulse_moves {
        true => 0.5 + 0.5 * (now * std::f32::consts::TAU / (2.0 * PULSE_S)).sin(),
        false => 0.0,
    };
    let bar = parts.place(Anchor::Centre, (0.0, ROW_AT + HEAT_DOWN), HEAT);
    parts.dim(ramp(heat - HEAT_FROM, HEAT_FADE), |parts| {
        let (warm, red, white) =
            (parts.colour(keys::CAUTION, 1.0), parts.colour(keys::DANGER, 1.0), parts.colour(keys::TEXT, 1.0));
        // Amber at first, red where the danger starts.
        let body = mix(mix(warm, red, ramp(heat - 0.3, HEAT_DANGER - 0.3)), white, 0.45 * pulse);
        let edge = Rect { w: bar.w + 1.6 * s, h: bar.h + 1.6 * s, ..bar };
        let full = edges(bar.min_x(), bar.min_y(), bar.min_x() + bar.w * heat.min(1.0), bar.max_y());
        // Where the danger starts.
        let mark = Rect::new(bar.min_x() + bar.w * HEAT_DANGER, bar.y, s, bar.h);
        let (track, tick) = (parts.colour(keys::INK, 0.62), parts.colour(keys::TEXT, 0.55));
        let mut shape = Shape::new().upright();
        if danger {
            let light = parts.colour(keys::DANGER, 0.35 + 0.3 * pulse);
            shape = shape.light((full.max_x(), bar.y), (22.0 * s, 14.0 * s), light);
        }
        parts.shape(shape.slab(edge, track).slab(full, body).slab(mark, tick));
        let side = HEAT_SIGN * s * (1.0 + 0.14 * pulse);
        let at = Rect::new(bar.min_x() - (HEAT_SIGN / 2.0 + 5.0) * s, bar.y, side, side);
        let shadow = Rect { x: at.x + 0.8 * s, y: at.y + 0.8 * s, ..at };
        let ink = parts.colour(keys::INK, 0.7);
        parts.push(icon("engine", shadow, ink, blackbox_ui::DEFAULT_Z));
        parts.push(icon("engine", at, body, blackbox_ui::DEFAULT_Z));
    });
}

/// Adds the `call` that rates the last shift, `age` seconds after it.
fn rate(parts: &mut Parts<'_>, call: Call, age: f32, motion: &Motion) {
    let grown = match motion.pulse_moves {
        true => 1.35 - 0.35 * ease_back(age, 1.4 * motion.slide),
        false => 1.0,
    };
    let whole = parts.place(Anchor::Centre, (0.0, ROW_AT - CALL_UP), CALL_BOX);
    let label = Label::stencil(call.words().to_uppercase(), CALL_SIZE * grown);
    let label = parts.fitted(label.colour(verdict_key(call.verdict)).justify(centred()), whole.w);
    parts.fade(ramp(age, motion.fade_in) * ramp(CALL_S - age, motion.fade_out));
    shade(parts, whole, CALL_SHADE);
    if call.verdict == DragShift::Perfect {
        let flash = 1.0 - ramp(age, 1.5 * motion.pulse);
        let light = parts.colour(keys::SUCCESS, 0.5 * flash);
        parts.shape(Shape::new().light((whole.x, whole.y), (0.45 * whole.w, 1.3 * whole.h), light));
    }
    parts.bare(label, whole);
}

#[cfg(test)]
mod tests;

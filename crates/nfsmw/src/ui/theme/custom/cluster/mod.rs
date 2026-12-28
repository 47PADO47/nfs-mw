//! The Custom drive cluster, in the bottom-right corner of the content box: one round, upright gauge, the counterpart of
//! the minimap in the other corner (`dial.rs`). The speed stands large in its middle, the revs run round it and swell
//! towards the red line, the gear is in the gap at the foot, and what the player spends fills the ring: the nitrous up the
//! left, the Speedbreaker up the right. It has no plate, only a soft shade that fades out past the ring.
//!
//! One component, [`Cluster`], draws all of it from the `Speedometer` slot; the theme claims the tachometer, gear,
//! nitrous, turbo and speedbreaker slots with nothing, so the Original pieces do not draw under it.
//!
//! The cluster reads [`CustomFeedCell`] every frame and keeps what animates between frames (the springs and pulses) in
//! the [`ClusterMemory`] the cell carries, since the theme builds a new component every frame. It honours
//! `[custom_hud]` scale, opacity, text size, high contrast and the palette through the layout and the tokens.
//!
//! Submodules:
//!
//! - [`frame`]: the gauge's place on screen and its units.
//! - [`memory`]: the springs, the pulses and the speedbreaker's rest, kept between frames.
//! - [`speed`]: the digits, the unit and the gear with its shift cue.
//! - [`revs`]: the rev ticks, when to change gear, and the boost.
//! - [`charges`]: the nitrous and the speedbreaker.
//! - [`advanced`]: the advanced row.

mod advanced;
mod charges;
mod frame;
mod launch;
#[cfg(test)]
mod logic_tests;
mod memory;
mod revs;
mod speed;
#[cfg(test)]
mod tests;

pub use frame::height;
pub use memory::{ClusterMemory, Spring};

use blackbox_ui::{Component, DEFAULT_Z, DrawList, LayoutCx, Rect};

use super::dial;
use super::feed::{CustomFeed, CustomFeedCell};
use super::parts::{Drawn, Parts};
use frame::Frame;

/// The Custom cluster component. Built per resolve from the shared feed; its memory lives in the feed cell.
pub struct Cluster {
    feed: CustomFeedCell,
    drawn: Drawn,
}

impl Cluster {
    /// The cluster that reads `feed` (the cell the Custom theme holds).
    pub fn new(feed: CustomFeedCell) -> Self {
        Self { feed, drawn: Drawn::default() }
    }
}

impl Component for Cluster {
    /// The cluster does not use `bounds`: it places itself in the content box from the feed's window.
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        self.drawn = draw(&self.feed.get(), self.feed.cluster(), cx);
    }

    fn build(&self, out: &mut DrawList) {
        self.drawn.build(out);
    }
}

/// The cluster's parts for one frame of `feed`, back to front, after stepping `memory` to the frame. The player's switches
/// take the gauges and, on the drag strip, the speed on its own.
fn draw(feed: &CustomFeed, memory: &ClusterMemory, cx: &LayoutCx<'_>) -> Drawn {
    let hud = &feed.hud;
    let cue = revs::shift_cue(hud, feed.transmission);
    let presented = memory.step(feed, cue);
    let hud_box = feed.frame();
    let frame = Frame::new(hud_box, feed.settings.text_size, hud);
    let mut parts = Parts::new(cx, hud_box, &feed.settings);
    dial::shade(&mut parts, frame.centre(), frame.unit(), DEFAULT_Z);
    if !hud.speedometer_hidden() {
        speed::draw(&mut parts, &frame, hud, feed.units);
    }
    if hud.gauges_hidden {
        return parts.finish();
    }
    revs::draw(&mut parts, &frame, hud, &presented);
    revs::boost(&mut parts, &frame, hud);
    for charge in charges::nitrous(hud, &presented).into_iter().chain([charges::speedbreaker(hud, &presented)]) {
        charges::draw(&mut parts, &frame, &charge);
    }
    speed::gear(&mut parts, &frame, hud, cue.then_some(presented.cue_pulse));
    if feed.settings.advanced_telemetry {
        advanced::draw(&mut parts, &frame, hud);
    }
    parts.finish()
}

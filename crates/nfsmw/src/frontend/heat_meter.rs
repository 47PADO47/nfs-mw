//! The heat meter of the car select and customization screens (`docs/specs/career-cooling.md`, section 4).

use blackbox_feng::fe_hash_upper;
use nfsmw_career::economy::cooling::{HeatMeter, Segment};

use super::logic::Cx;

/// The meter's group, the multiplier image and its zoom twin.
pub(super) const GROUP: u32 = 0xf249_2598;
const MULTIPLIER: u32 = 0x5ffe_e1d8;
const MULTIPLIER_ZOOM: u32 = 0xe637_955c;
/// The segments' scripts: lit, dark, and the blink of heat that the previewed part takes off.
const ON: u32 = 0x0000_063c;
const OFF: u32 = 0x0000_ccfa;
const COOL: u32 = 0x0013_ff6c;
/// The zoom twin's script when the previewed heat changes.
const ZOOM: u32 = 0x0020_9c24;

const fn script(segment: Segment) -> u32 {
    match segment {
        Segment::Off => OFF,
        Segment::Cool => COOL,
        Segment::On => ON,
    }
}

/// Shows the meter for the car's heat and the heat with the previewed part. Running scripts go on, so it can be called every frame.
pub(super) fn draw(cx: &mut Cx, current: f32, preview: f32) {
    cx.hide(GROUP, false);
    let meter = HeatMeter::new(current, preview);
    let texture = fe_hash_upper(&format!("HEAT_X{}", meter.multiplier));
    for name in [MULTIPLIER, MULTIPLIER_ZOOM] {
        if let Some(object) = cx.object(name) {
            cx.rt.set_texture(object, texture);
        }
    }
    for (index, segment) in meter.segments.into_iter().enumerate() {
        let Some(object) = cx.object(fe_hash_upper(&format!("HEAT_BASE_LED_{}", index + 1))) else { continue };
        if cx.rt.script_of(object) != Some(script(segment)) {
            cx.rt.run_script(object, script(segment));
        }
    }
    let heat = preview.to_bits() as usize;
    let previous = cx.memory.insert(format!("heat-meter:{:?}", cx.package), heat);
    if previous.is_some_and(|previous| previous != heat) {
        cx.script(MULTIPLIER_ZOOM, ZOOM);
    }
}

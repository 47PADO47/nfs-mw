//! Full-screen drag instruments. The gearbox rates a shift before it drops the rpm.

use blackbox_feng::{ObjectRef, PackageId, Runtime, fe_hash_upper, runtime::INIT_SCRIPT};
use blackbox_vehicle::drivetrain::DragShift;

use super::gauges::ensure_script;
use super::state::HudState;

pub(super) const LIGHT: u32 = 0x25cf_2f74;
pub(super) const HOT_LIGHT: u32 = 0x88a5_6517;

pub(super) struct Instruments {
    heat_bar: Option<ObjectRef>,
    heat_icon: Option<ObjectRef>,
    light: Option<ObjectRef>,
    hot_light: Option<ObjectRef>,
    message: Option<ObjectRef>,
    text: [Option<ObjectRef>; 2],
    gear: i32,
    rpm: f32,
}

impl Instruments {
    pub fn new(rt: &Runtime, package: PackageId) -> Self {
        let find = |hash| rt.find(package, hash);
        Self {
            heat_bar: find(0x7996_c8b1),
            heat_icon: find(0x0240_496a),
            light: find(LIGHT),
            hot_light: find(HOT_LIGHT),
            message: find(super::gauges::PERFECT_SHIFT),
            text: [find(0xf885_50a7), find(0x6684_2662)],
            gear: 0,
            rpm: 0.0,
        }
    }

    pub fn apply(&mut self, rt: &mut Runtime, s: &HudState) {
        let readout = s.telemetry.drag;
        let heat = readout.map_or(0.0, |d| d.heat).clamp(0.0, 1.0);
        let pulse = fe_hash_upper("OVERHEAT_PULSE");
        if let Some(bar) = self.heat_bar {
            rt.set_mask_rotation(bar, (heat - 1.0) * 26.5);
            ensure_script(rt, bar, if heat > 0.5 { pulse } else { INIT_SCRIPT });
        }
        if let Some(icon) = self.heat_icon {
            let script = match heat {
                h if h > 0.5 => pulse,
                h if h > 0.1 => fe_hash_upper("ACTIVATE"),
                _ => INIT_SCRIPT,
            };
            ensure_script(rt, icon, script);
        }
        let potential = readout.and_then(|d| d.potential);
        let hot = potential == Some(DragShift::OverRev) && heat > 0.5;
        if let Some(o) = self.hot_light {
            rt.set_hidden(o, !hot);
            if hot {
                ensure_script(rt, o, pulse);
            }
        }
        if let Some(o) = self.light {
            let script = match potential {
                Some(DragShift::Good) => Some("PulseBlue"),
                Some(DragShift::Perfect) => Some("PulseGreen"),
                Some(DragShift::OverRev) if !hot => Some("PulseRed"),
                _ => None,
            };
            rt.set_hidden(o, script.is_none());
            if let Some(name) = script {
                ensure_script(rt, o, fe_hash_upper(name));
            }
        }

        let up = self.gear >= 1 && s.gear > self.gear;
        let previous_rpm = self.rpm;
        self.gear = s.gear;
        self.rpm = s.rpm;
        if !up {
            return;
        }
        let result = match readout {
            Some(d) => d.last,
            None => (previous_rpm >= s.red_line * 0.95).then_some(DragShift::Perfect),
        };
        let (script, label) = match result {
            Some(DragShift::Early) => ("EARLY", 0x2202_b5b9),
            Some(DragShift::Good) => ("GOOD", 0x27d2_dd45),
            Some(DragShift::Perfect) => ("PERFECT", 0x0598_b065),
            Some(DragShift::OverRev) => ("OVERREV", 0xdf61_b3e5),
            None => return,
        };
        for o in self.text.into_iter().flatten() {
            rt.set_label(o, label);
        }
        if let Some(o) = self.message {
            rt.run_script(o, fe_hash_upper(script));
        }
    }
}

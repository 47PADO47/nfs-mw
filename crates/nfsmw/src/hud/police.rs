//! Free-roam radar and the pursuit counters; authored objects, no placeholder text.

use blackbox_feng::{ObjectRef, PackageId, Runtime};

use super::HudState;

mod heat;

/// Original PC ground detector range, metres (`docs/specs/hud-pursuit-state.md`).
pub const RADAR_RANGE: f32 = 300.0;

/// What the detector has found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadarTarget {
    Cop,
    /// A speed camera the player can still score on.
    Camera,
}

/// The nearest target in the detector's cone and range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadarHud {
    pub target: RadarTarget,
    /// Signed angle from the player's heading toward the target (left positive).
    pub angle: f32,
    pub distance: f32,
}

impl RadarHud {
    pub fn cop(angle: f32, distance: f32) -> Self {
        Self { target: RadarTarget::Cop, angle, distance }
    }

    pub fn camera(angle: f32, distance: f32) -> Self {
        Self { target: RadarTarget::Camera, angle, distance }
    }

    pub fn normalized_range(self) -> f32 {
        (self.distance / RADAR_RANGE).clamp(0.0, 1.0)
    }
}

/// The cop icon and the numbers light up for 3.6 s.
const FLASH: u32 = 0x4F90_CF9B;
/// They rest, dimmed.
const REST: u32 = 0xFB12_D252;
/// A second cop icon leaves.
const LEAVES: u32 = 0x579D_BC92;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Counts {
    engaged: u32,
    damaged: u32,
}

/// Starts `script` unless the object is on it already.
fn play(rt: &mut Runtime, object: Option<ObjectRef>, script: u32) {
    let Some(object) = object.filter(|object| rt.script_of(*object) != Some(script)) else { return };
    rt.run_script(object, script);
}

pub(super) struct Binding {
    heat: heat::Binding,
    heat_group: Option<ObjectRef>,
    engaged: Option<ObjectRef>,
    damaged: Option<ObjectRef>,
    icon: Option<ObjectRef>,
    icon_left: Option<ObjectRef>,
    /// The counts of the last chase frame: the original keeps them from one chase to the next.
    seen: Counts,
    radar: super::radar::Binding,
}

impl Binding {
    pub fn new(rt: &Runtime, package: PackageId) -> Self {
        Self {
            heat: heat::Binding::new(rt, package),
            heat_group: rt.find(package, 0xC46A_80A9),
            engaged: rt.find(package, 0x8149_18CA),
            damaged: rt.find(package, 0x5FA7_0D4C),
            icon: rt.find(package, 0x3787_231C),
            icon_left: rt.find(package, 0x3B99_19A8),
            seen: Counts::default(),
            radar: super::radar::Binding::new(rt, package),
        }
    }

    pub fn advance(&mut self, dt: f32) {
        self.radar.advance(dt);
    }

    pub fn radar_reveal(&self) -> f32 {
        self.radar.reveal()
    }

    pub fn apply(&mut self, rt: &mut Runtime, state: &HudState, mirror: bool) {
        // A second world has no map and no police: the detector's disc stays hidden.
        if state.second_world {
            self.radar.hide(rt, mirror);
            return;
        }
        self.radar.apply(rt, state, mirror);
        self.heat.apply(rt, state.vehicle_heat);
        if let Some(group) = self.heat_group {
            rt.set_alpha(group, 255);
        }
        for (object, count) in [(self.engaged, state.cops_engaged), (self.damaged, state.cops_damaged)] {
            if let Some(object) = object {
                rt.set_text(object, count.to_string());
            }
        }
        if state.pursuit.is_some() {
            self.react(rt, Counts { engaged: state.cops_engaged, damaged: state.cops_damaged });
        }
    }

    /// Starts the package's reactions to a changed count (`docs/specs/hud-pursuit.md`, "Counter reactions").
    fn react(&mut self, rt: &mut Runtime, now: Counts) {
        let before = std::mem::replace(&mut self.seen, now);
        if now.engaged > before.engaged {
            play(rt, self.icon, FLASH);
        }
        if now.engaged < before.engaged {
            play(rt, self.icon, REST);
            play(rt, self.icon_left, LEAVES);
        }
        if now.damaged > before.damaged {
            play(rt, self.damaged, FLASH);
        }
    }
}

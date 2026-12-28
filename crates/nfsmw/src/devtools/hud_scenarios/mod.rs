//! Deterministic HUD scenarios (`--hud-scenario <name>`): development fixtures that put the HUD in a known state (free
//! roam, a race, a chase, a damaged car, a notification preemption, the map modes) for checking it by eye and for the
//! screenshot matrix (`tools/hud_shots.ps1`, `tools/hud_shots.sh`). Usage: `docs/specs/custom-hud-scenarios.md`.
//!
//! These are dev fixtures, not game data: synthetic numbers chosen to exercise the layout, with no game data copied
//! into them. A frame drawn from one carries a `SCENARIO: <name>` label in the top-left corner, so a screenshot of
//! fixture data cannot be taken for gameplay.
//!
//! **They are off unless the hidden `--hud-scenario` flag is given.** Without it no [`ActiveScenario`] resource exists:
//! the system that writes the fixture over the scene's state does not run, the label is not drawn and the settings are
//! left as they are. The production path only carries the injection points (the run option, the system's registration
//! in the HUD plugin and the label's call in the UI pass), all keyed on that resource or that option.
//!
//! The same scenario gives the same state on the same frame: the values are fixed, the camera the world markers project
//! through is the fixture's own, and the events are stepped by the frame count since the HUD came up.
//!
//! - `common`: the fixture car, its camera and the state every scenario starts from.
//! - `driving`: free roam, the police detector, a speed camera missed, the damaged car and the notification preemption.
//! - `race`: the race intro, the race under way, a speed trap race, the results and the drag strip.
//! - `pursuit`: the chase, the search, the cool-down, the escape and the milestones of a career chase.
//! - `arrest`: the police camera of a bust.
//! - `map`: the GPS route under the centred and the expanded map.
//! - `inject`: the resource, the settings a run starts with, the system that writes the state, and the label.

mod arrest;
mod common;
mod driving;
mod inject;
mod map;
mod pursuit;
mod race;
#[cfg(test)]
mod tests;

use std::fmt;
use std::str::FromStr;

#[cfg(test)]
pub use arrest::FLASH_FRAME;
#[cfg(test)]
pub use common::VIEWPORT;
#[cfg(test)]
pub use driving::{DETECTOR_FRAMES, PREEMPT_FRAME};
pub use inject::{ActiveScenario, apply, label, switch};
#[cfg(test)]
pub use pursuit::{CALLED, COOLS, OVER, REACHED_FRAME, RISE_FRAME, THERE};
#[cfg(test)]
pub use race::{CAMERAS, GEAR_FRAMES};

use crate::hud::HudState;
use crate::settings::hud::MapMode;

/// One deterministic HUD state, named on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudScenario {
    /// Cruising in free roam, no race and no chase, with a place to discover on the map.
    FreeRoam,
    /// Free roam with the police detector: nothing found, then a cop far off, at one side and close by, then a speed camera.
    Detector,
    /// Free roam as a cop comes nearer from the side and crosses the road ahead.
    CopNears,
    /// Free roam past a speed camera, too slow for it.
    CameraMiss,
    /// Free roam as a message arrives on the phone, over and over.
    Letter,
    /// A circuit's grid: the countdown at three.
    RaceIntro,
    /// The start of a circuit: the countdown, a perfect start, and two lines soon after each other.
    RaceStart,
    /// A circuit under way: second of six on lap two, the leader a little ahead.
    Racing,
    /// A speed trap race: a camera ahead, and one passed now and then.
    SpeedTrap,
    /// A finished race handing off to the results screens.
    RaceResults,
    /// A drag race: the revs climb through each gear's window, and each shift is rated differently.
    Drag,
    /// A chase at heat three: two cops and the helicopter in sight, a roadblock reported.
    PursuitActive,
    /// Contact lost a few seconds ago: the police search from where they last saw the player.
    Search,
    /// The cool-down meter up, the player in a hiding spot.
    Cooldown,
    /// The player got away.
    Escape,
    /// Cop cars wrecked in the chase: one alone, then three in a row, each with its takedown line.
    Takedown,
    /// The backup the police called: its countdown, its last seconds and its arrival, over and over.
    Backup,
    /// The race of `racing` with the police after the player in every phase, then the end of the race while they still are.
    RaceChase,
    /// A career chase with four milestones: one rises, and is reached a while later.
    Milestones,
    /// The chase with the Speedbreaker used until little is left of it, then let go, over and over.
    Speedbreaker,
    /// The chase with the nitrous burnt and refilled, the Speedbreaker filling from nothing and the heat going up a level.
    Charges,
    /// The arrest: the HUD hidden under the police camera, whose flash fires a while later.
    Busted,
    /// A race's message card ("Six days later") over a hidden HUD.
    MessageCard,
    /// A blown tyre, a punctured one and heavy body damage.
    CriticalDamage,
    /// A Low notice and two Medium ones up, then a Critical event that displaces the Low one.
    NotifyPreempt,
    /// Free roam with a GPS route two turns long, the map compact.
    MapCompact,
    /// The same with the map centred.
    MapCentered,
    /// The same with the map expanded.
    MapExpanded,
}

impl HudScenario {
    /// Every scenario, in the order the screenshot matrix renders them.
    pub const ALL: [Self; 28] = [
        Self::FreeRoam,
        Self::Detector,
        Self::CopNears,
        Self::CameraMiss,
        Self::Letter,
        Self::RaceIntro,
        Self::RaceStart,
        Self::Racing,
        Self::SpeedTrap,
        Self::RaceResults,
        Self::Drag,
        Self::PursuitActive,
        Self::Search,
        Self::Cooldown,
        Self::Escape,
        Self::Takedown,
        Self::Backup,
        Self::RaceChase,
        Self::Milestones,
        Self::Speedbreaker,
        Self::Charges,
        Self::Busted,
        Self::MessageCard,
        Self::CriticalDamage,
        Self::NotifyPreempt,
        Self::MapCompact,
        Self::MapCentered,
        Self::MapExpanded,
    ];

    /// The name the command line takes.
    pub fn name(self) -> &'static str {
        match self {
            Self::FreeRoam => "free-roam",
            Self::Detector => "detector",
            Self::CopNears => "cop-nears",
            Self::CameraMiss => "camera-miss",
            Self::Letter => "letter",
            Self::RaceIntro => "race-intro",
            Self::RaceStart => "race-start",
            Self::Racing => "racing",
            Self::SpeedTrap => "speed-trap",
            Self::RaceResults => "race-results",
            Self::Drag => "drag",
            Self::PursuitActive => "pursuit-active",
            Self::Search => "search",
            Self::Cooldown => "cooldown",
            Self::Escape => "escape",
            Self::Takedown => "takedown",
            Self::Backup => "backup",
            Self::RaceChase => "race-chase",
            Self::Milestones => "milestones",
            Self::Speedbreaker => "speedbreaker",
            Self::Charges => "charges",
            Self::Busted => "busted",
            Self::MessageCard => "message-card",
            Self::CriticalDamage => "critical-damage",
            Self::NotifyPreempt => "notify-preempt",
            Self::MapCompact => "map-compact",
            Self::MapCentered => "map-centered",
            Self::MapExpanded => "map-expanded",
        }
    }

    /// The map mode the scenario runs with; `None` keeps the default.
    pub fn map_mode(self) -> Option<MapMode> {
        match self {
            Self::MapCompact => Some(MapMode::Compact),
            Self::MapCentered => Some(MapMode::Centered),
            Self::MapExpanded => Some(MapMode::Expanded),
            _ => None,
        }
    }

    /// The HUD state of `frame` (counted from 0, the first frame the HUD is up), for a window of `viewport` logical
    /// pixels. The events of a frame are new on that frame only: `events_frame` moves on every frame.
    pub fn state(self, frame: u64, viewport: [f32; 2]) -> HudState {
        let mut state = match self {
            Self::Detector => driving::detector(frame, viewport),
            Self::CopNears => driving::cop_nears(frame, viewport),
            Self::CameraMiss => driving::camera_miss(frame, viewport),
            Self::Letter => driving::letter(frame, viewport),
            Self::SpeedTrap => race::speed_trap(frame, viewport),
            Self::Milestones => pursuit::milestones(frame, viewport),
            Self::Speedbreaker => pursuit::speedbreaker(frame, viewport),
            Self::Charges => pursuit::charges(frame, viewport),
            Self::Takedown => pursuit::takedown(frame, viewport),
            Self::Backup => pursuit::backup(frame, viewport),
            Self::RaceChase => pursuit::race_chase(frame, viewport),
            Self::RaceIntro => race::intro(frame, viewport),
            Self::RaceStart => race::start(frame, viewport),
            Self::Drag => race::drag(frame, viewport),
            Self::Busted => arrest::busted(frame, viewport),
            _ => self.fixture(viewport),
        };
        state.events = self.events(frame, std::mem::take(&mut state.events));
        state.events_frame = frame + 1;
        state
    }

    /// The fixture as its first frame shows it, with the events that open it.
    fn fixture(self, viewport: [f32; 2]) -> HudState {
        match self {
            Self::FreeRoam => driving::free_roam(viewport),
            Self::Detector => driving::detector(0, viewport),
            Self::CopNears => driving::cop_nears(0, viewport),
            Self::CameraMiss => driving::camera_miss(0, viewport),
            Self::Letter => driving::letter(0, viewport),
            Self::RaceIntro => race::intro(0, viewport),
            Self::RaceStart => race::start(0, viewport),
            Self::Racing => race::racing(viewport),
            Self::SpeedTrap => race::speed_trap(0, viewport),
            Self::RaceResults => race::results(viewport),
            Self::Drag => race::drag(0, viewport),
            Self::PursuitActive => pursuit::active(viewport),
            Self::Search => pursuit::search(viewport),
            Self::Cooldown => pursuit::cooldown(viewport),
            Self::Escape => pursuit::escape(viewport),
            Self::Takedown => pursuit::takedown(0, viewport),
            Self::Backup => pursuit::backup(0, viewport),
            Self::RaceChase => pursuit::race_chase(0, viewport),
            Self::Milestones => pursuit::milestones(0, viewport),
            Self::Speedbreaker => pursuit::speedbreaker(0, viewport),
            Self::Charges => pursuit::charges(0, viewport),
            Self::Busted => arrest::busted(0, viewport),
            Self::MessageCard => race::message_card(viewport),
            Self::CriticalDamage => driving::critical_damage(viewport),
            Self::NotifyPreempt => driving::free_roam(viewport),
            Self::MapCompact | Self::MapCentered | Self::MapExpanded => map::route(viewport),
        }
    }

    /// The events of `frame`: the opening ones on the first frame, none after, except for the scenarios that step. The
    /// cameras' scenarios say their own.
    fn events(self, frame: u64, opening: Vec<crate::hud::HudEvent>) -> Vec<crate::hud::HudEvent> {
        if self == Self::NotifyPreempt {
            return driving::preempt_events(frame);
        }
        match frame {
            _ if matches!(self, Self::SpeedTrap | Self::CameraMiss) => opening,
            0 => opening,
            _ => Vec::new(),
        }
    }
}

impl fmt::Display for HudScenario {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for HudScenario {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let wanted = s.trim().to_ascii_lowercase();
        if let Some(scenario) = Self::ALL.into_iter().find(|scenario| scenario.name() == wanted) {
            return Ok(scenario);
        }
        let names: Vec<&str> = Self::ALL.iter().map(|scenario| scenario.name()).collect();
        Err(format!("unknown HUD scenario {s:?} (expected one of: {})", names.join(", ")))
    }
}

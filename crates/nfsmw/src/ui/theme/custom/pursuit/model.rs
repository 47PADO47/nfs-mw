//! What the pursuit panel shows on one frame (`docs/specs/custom-hud/pursuit.md` section 2), as plain data. Each field
//! is present only where the chase computes it, the detail level asks for it and `[custom_hud] pursuit_info` allows it;
//! with `pursuit_info` off only the status and the cooldown bar remain, the minimum needed to play. What the original's
//! board shows is there at every level; the Advanced preset adds when the police last saw the car and the running cost.

use super::super::memory::heat_level;
use super::super::mode::Detail;
use crate::hud::{HudState, PursuitPhase};

/// The status the panel names, for the three phases of a running chase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// A cop has the player in sight.
    Active,
    /// Contact is lost; the cooldown meter is not up yet.
    Search,
    /// The cooldown meter is up and filling.
    Cooldown,
}

impl Status {
    /// The status of `phase`; `None` when no chase runs (the panel leaves at the end of a chase too).
    pub fn of(phase: PursuitPhase) -> Option<Self> {
        match phase {
            PursuitPhase::Active => Some(Status::Active),
            PursuitPhase::Search => Some(Status::Search),
            PursuitPhase::Cooldown => Some(Status::Cooldown),
            PursuitPhase::None | PursuitPhase::Escaped | PursuitPhase::Busted => None,
        }
    }
}

/// The panel's fields.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelModel {
    pub status: Status,
    /// The heat level, the game's own number.
    pub heat: Option<u32>,
    /// Seconds since the chase began.
    pub duration: Option<f32>,
    /// The bounty the chase has earned so far (career only).
    pub bounty: Option<u32>,
    /// How far the cooldown is, 0 to 1, while the original's cooldown bar is up (`PursuitHud::cooldown_shown`), from 0 on.
    pub cooldown: Option<f32>,
    /// Where the police last saw the player, seconds ago; only in `Search`; Advanced.
    pub last_seen: Option<f32>,
    /// Whether the hiding mark is up: in the cooldown, while a hiding spot takes the player in.
    pub hiding: bool,
    /// The original's signed meter, through the whole chase but the cooldown: 1 busted, 0 neither, -1 getting away.
    pub swing: Option<f32>,
    /// The chase's cost to the state; Advanced.
    pub cost_to_state: Option<u32>,
    pub cops: Option<Cops>,
    /// Seconds until the backup the police called is there, while some is on its way.
    pub backup: Option<f32>,
}

/// The board's counts of cop cars.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cops {
    /// Still to shake off in this wave.
    pub engaged: u32,
    pub damaged: u32,
    pub wrecked: u32,
}

impl PanelModel {
    /// The panel of `hud` at `detail`; `None` when no chase runs.
    pub fn of(hud: &HudState, detail: Detail, pursuit_info: bool) -> Option<Self> {
        let status = Status::of(hud.pursuit_phase)?;
        let chase = hud.pursuit.as_ref();
        let cooldown = chase.filter(|chase| chase.cooldown_shown()).map(|chase| chase.evade.clamp(0.0, 1.0));
        let bare = Self {
            status,
            heat: None,
            duration: None,
            bounty: None,
            cooldown,
            last_seen: None,
            hiding: chase.is_some_and(|chase| chase.hiding_shown()),
            swing: None,
            cost_to_state: None,
            cops: None,
            backup: None,
        };
        if !pursuit_info {
            return Some(bare);
        }
        let all = detail == Detail::Advanced;
        let last_seen =
            hud.police_intel.last_known.map(|known| known.age_secs).filter(|_| all && status == Status::Search);
        Some(Self {
            heat: heat_level(hud),
            duration: chase.map(|chase| chase.secs),
            bounty: hud.context.chase_bounty,
            last_seen,
            swing: chase.filter(|chase| !chase.cooldown_shown()).map(|chase| chase.busted.clamp(-1.0, 1.0)),
            cost_to_state: (all && !hud.score_hidden).then_some(hud.police_intel.cost_to_state),
            cops: chase.map(|chase| Cops {
                engaged: hud.cops_engaged,
                damaged: hud.cops_damaged,
                wrecked: chase.cops_destroyed,
            }),
            backup: chase.map(|chase| chase.backup_eta).filter(|eta| *eta > 0.0 && status != Status::Cooldown),
            ..bare
        })
    }

    /// The heat counts as high: the panel steps up its contrast and the number's weight, never flashing.
    pub fn high_heat(&self) -> bool {
        self.heat.is_some_and(|heat| heat >= HIGH_HEAT)
    }
}

/// The heat level from which the panel shows escalation.
pub const HIGH_HEAT: u32 = 4;

//! The traffic lights of the world: the controller and its clock, the lamps of the map that show it, and who stops for them.

use blackbox_roads::{Light, RoadNetwork, SignalController, TurnSide};

use super::manners::Lights;
use super::signal_props::SignalLamps;
use crate::scenes::world::props::PropWorld;

/// Which of the extensions run now (`scene.rs`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JunctionRules {
    /// The `traffic_lights` setting: cars stop for the lights.
    pub lights: bool,
    /// The `turn_signals` setting: cars signal.
    pub indicators: bool,
    /// Nothing scripted needs the traffic to behave as the original's: no race, no chase, no scene.
    pub free: bool,
}

pub struct Junctions {
    pub controller: SignalController,
    /// Simulated seconds on the controller's clock.
    pub time: f32,
    /// A colour the lit lamps are shown in whatever the clock says (`signals force`, for looking at a light in each state;
    /// the cars keep to the clock).
    pub force: Option<Light>,
    /// The real traffic-light props that serve the approaches (`signal_props.rs`).
    pub lamps: SignalLamps,
    pub rules: JunctionRules,
    /// Whether each junction shows a burning light, and the side each car signals: scratch of the step.
    shown: Vec<bool>,
    sides: Vec<Option<TurnSide>>,
}

impl Junctions {
    pub fn new(network: &RoadNetwork) -> Self {
        Self {
            controller: SignalController::new(network),
            time: 0.0,
            force: None,
            lamps: SignalLamps::default(),
            rules: JunctionRules::default(),
            shown: Vec::new(),
            sides: Vec::new(),
        }
    }

    /// Reads which junctions show a light and what the cars signal, for [`Self::lights`]. Cars never stop for a light that
    /// nobody can see: a junction counts while a head on it stands and burns.
    pub fn observe(&mut self, props: &PropWorld, sides: impl Iterator<Item = Option<TurnSide>>) {
        if !(self.rules.lights || self.rules.indicators) {
            return;
        }
        self.sides.clear();
        self.sides.extend(sides);
        self.shown.clear();
        self.shown.resize(self.controller.junctions().len(), false);
        for (approach, lamp) in self.lamps.lights() {
            if lamp.prop.is_none_or(|id| props.fixture_powered(id)) {
                self.shown[self.controller.approaches()[approach].junction] = true;
            }
        }
    }

    /// The junctions as `vehicles` cars see them, or `None` when both extensions are off.
    pub fn lights(&self, vehicles: usize) -> Option<Lights<'_>> {
        let JunctionRules { lights, indicators, free } = self.rules;
        (lights || indicators).then_some(Lights {
            controller: &self.controller,
            time: self.time,
            shown: &self.shown,
            obey: lights && free,
            plan: free,
            sides: &self.sides,
            vehicles,
        })
    }

    /// Whether the cars show their indicators.
    pub fn indicators(&self) -> bool {
        self.rules.indicators
    }
}

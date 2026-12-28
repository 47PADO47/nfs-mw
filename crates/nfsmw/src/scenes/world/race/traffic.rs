//! Ambient traffic follows event percentages and patterns without rescaling the actor budget.

use nfsmw_data::gameplay::{RaceParams, RaceType};

use blackbox_race::Course;
use blackbox_roads::Route;

use super::shortcuts::Shortcut;
use super::{RaceSession, Stage};
use crate::scenes::world::WorldScene;

#[cfg(test)]
pub(super) mod installed_tests;

impl RaceSession {
    pub(in crate::scenes::world) fn traffic_context(&self) -> (u32, Option<&str>) {
        let params = &self.origin.race.params;
        let density = match self.kind {
            // Scripted drag traffic has its own route and spawning adapter.
            RaceType::Drag => 0,
            _ => density(params, self.options.traffic),
        };
        (density, params.traffic_pattern.as_deref())
    }

    /// Whether the race does not run yet: the roads stay empty until the countdown
    /// (`docs/specs/traffic-race-population.md` section 2).
    pub(in crate::scenes::world) fn holds_traffic(&self) -> bool {
        waits(&self.stage)
    }
}

impl WorldScene {
    /// Traffic may appear on the main road and on any of the alternatives.
    pub(super) fn start_race_traffic(
        &mut self,
        course: &Course,
        route: Option<&Route>,
        shortcuts: &[Shortcut],
        params: &RaceParams,
    ) {
        self.flush_race_traffic();
        let Some(traffic) = self.traffic.as_mut() else { return };
        traffic.prepare_drag_traffic(&params.drag_traffic, !self.rules.lockstep_streaming);
        let Some(route) = route.filter(|_| course.finish.is_some()) else { return };
        traffic.set_race_roads(Some(route), shortcuts.iter().map(|s| &s.path));
    }

    pub(super) fn flush_race_traffic(&mut self) {
        let Some(traffic) = self.traffic.as_mut() else { return };
        traffic.flush_traffic();
        traffic.set_race_roads(None, []);
    }
}

fn waits(stage: &Stage) -> bool {
    matches!(stage, Stage::Loading { .. } | Stage::Intro { .. } | Stage::Staged { .. })
}

fn density(params: &RaceParams, selected: Option<i32>) -> u32 {
    let stored = match params.force_traffic_density > 0 {
        true => params.force_traffic_density,
        false => params.traffic_level,
    };
    selected.unwrap_or(stored).clamp(0, 100) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traffic_parity_event_density_uses_the_stored_level_and_explicit_options() {
        let params = RaceParams { traffic_level: 30, ..Default::default() };
        assert_eq!(density(&params, None), 30);
        let forced = RaceParams { force_traffic_density: 45, ..params };
        assert_eq!(density(&forced, None), 45);
        assert_eq!(density(&forced, Some(10)), 10);
        assert_eq!(density(&forced, Some(-10)), 0);
        assert_eq!(density(&forced, Some(150)), 100);
    }

    #[test]
    fn traffic_race_population_the_roads_stay_empty_until_the_race_runs() {
        assert!(waits(&Stage::Loading { waited: 1.0 }));
        assert!(waits(&Stage::Staged { lead: 180 }));
        assert!(!waits(&Stage::Running));
        assert!(!waits(&Stage::Results { left: 2.0 }));
    }
}

//! A race's route on the road graph: the road from the grid through every gate of every lap, built once when the race
//! starts. The race's barrier lines close the roads they cross while it is searched, and each leg falls back to a
//! looser search when the strict one finds nothing (`blackbox_roads::build_route`). A leg counts only when its centre
//! line passes through its gate. Spec: `docs/specs/ai-racers-route.md` section 2.

use std::sync::Arc;

use blackbox_race::Gate;
use blackbox_roads::{
    ActiveBarrier, Goal, LegPath, LegSource, RoadNetwork, Route, SegmentFilter, build_route, closest_segment, flags,
    mark_barrier_crossings,
};

use super::TrafficWorld;

#[cfg(test)]
mod shortcut_tests;

impl TrafficWorld {
    /// The route from `start` through `gates` in order (every lap's), with `lines` the race's barrier lines. The road at
    /// the start keeps no barrier flag, as in free roam. The network's barrier flags are clear afterwards.
    pub fn build_race_route(&mut self, start: Goal, gates: &[Gate], lines: &[ActiveBarrier]) -> Route {
        let goals: Vec<Goal> = gates.iter().map(|g| Goal { position: g.centre, forward: g.forward }).collect();
        let exempt: Vec<u16> =
            closest_segment(&self.network, &self.index, start.position, start.forward, 1.0, SegmentFilter::default())
                .and_then(|located| self.network.segment(located.segment).road)
                .into_iter()
                .collect();
        let through_gate = |leg: usize, points: &[glam::Vec3]| passes(&gates[leg], points);
        let (route, sources) =
            build_route(&mut self.network, &self.index, start, &goals, (lines, &exempt), through_gate);
        let count = |source: LegSource| sources.iter().filter(|&&s| s == source).count();
        log::info!(
            "race route: {} leg(s), {:.0} m: {} closed, {} with the ends opened, {} open, {} missing",
            sources.len(),
            route.length,
            count(LegSource::Closed),
            count(LegSource::OpenEnds),
            count(LegSource::Open),
            count(LegSource::Missing)
        );
        route
    }

    /// The road graph with the crossings of `lines` closed, for another search of leg `index` of `route`.
    pub(super) fn race_network(&self, route: &Route, index: usize, lines: &[ActiveBarrier]) -> RoadNetwork {
        // Base-route construction clears its temporary flags. Shortcuts need the same race context without
        // changing the graph used by police, free roam or another route search.
        let mut net = self.network.clone();
        let start = route.legs[0].from;
        let exempt: Vec<u16> =
            closest_segment(&net, &self.index, start.position, start.forward, 1.0, SegmentFilter::default())
                .and_then(|located| net.segment(located.segment).road)
                .into_iter()
                .collect();
        mark_barrier_crossings(&mut net, &self.index, lines, &exempt);
        // The base leg may have needed its endpoint/open fallback. Preserve its accepted road, not new crossings.
        let both = flags::CROSSES_BARRIER | flags::CROSSES_DRIVE_THROUGH_BARRIER;
        for step in &route.steps[route.legs[index].steps.clone()] {
            net.segments[usize::from(step.segment)].flags &= !both;
        }
        net
    }

    /// `route` with the legs `replaced` names driven along their new road.
    pub fn splice_route(&self, route: &Route, replaced: &[(usize, LegPath)]) -> Route {
        route.spliced(&self.network, replaced)
    }

    /// Where the player's car goes back onto `route` on leg `leg` after a reset (`race/reset.rs`).
    pub fn race_reset_spot(
        &self,
        route: &Route,
        leg: usize,
        variants: &[LegPath],
        near: glam::Vec3,
    ) -> Option<(glam::Vec3, glam::Vec3)> {
        crate::scenes::world::race::reset::reset_spot(&self.network, route, leg, variants, near)
    }

    /// The racer `id` follows `route` from now on (`ai/racer.rs`).
    pub fn set_racer_route(&mut self, id: usize, route: Arc<Route>) {
        if let Some(racer) = self.racer_mut(id) {
            racer.route = Some(route);
        }
    }
}

/// Whether the polyline `points` passes through `gate`.
pub(in crate::scenes::world) fn passes(gate: &Gate, points: &[glam::Vec3]) -> bool {
    points.windows(2).any(|pair| gate.touches(pair[0], pair[1]))
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    #[test]
    fn a_line_through_the_gate_passes_and_one_beside_it_does_not() {
        let gate = Gate::new(Vec3::new(0.0, 0.0, 100.0), Vec3::Z, Vec3::Y, [2.0, 20.0, 10.0]);
        let through: Vec<Vec3> = (0..60).map(|i| Vec3::new(1.0, 0.5, i as f32 * 2.0)).collect();
        assert!(passes(&gate, &through));
        let beside: Vec<Vec3> = through.iter().map(|p| *p + Vec3::X * 30.0).collect();
        assert!(!passes(&gate, &beside));
        assert!(!passes(&gate, &through[..40]), "a line that stops short of the gate");
    }
}

//! Main road and faster branches through the race's shortcut markers. The driver
//! decides when each leg enters the path window. See docs/specs/ai-racers-route.md section 2.

use std::sync::Arc;

use blackbox_roads::{ActiveBarrier, Goal, LegPath, RandomSource, Route, SplitMix};
use nfsmw_data::gameplay::{ShortcutMarker, world_heading};

use crate::scenes::world::ai::TrafficWorld;

/// A shortcut a racer may take: the legs it replaces (the same leg of every lap) and their road through the marker.
#[derive(Debug, Clone)]
pub(in crate::scenes::world) struct Shortcut {
    pub required: Vec<ShortcutMarker>,
    pub legs: Vec<usize>,
    pub path: LegPath,
    pub line: Route,
}

/// Where each of `markers` is and the way it points.
pub(super) fn marker_goals(markers: &[ShortcutMarker]) -> Vec<Goal> {
    let goal = |m: &ShortcutMarker| Goal { position: m.position, forward: world_heading(m.heading_deg) };
    markers.iter().map(goal).collect()
}

/// The shortest path is often itself a shortcut. Keep each such path as an
/// option, then give drivers that decline it the last legal, uncut road.
pub(super) fn plan(
    traffic: &TrafficWorld,
    route: Arc<Route>,
    markers: &[ShortcutMarker],
    lines: &[ActiveBarrier],
) -> (Arc<Route>, Vec<Shortcut>) {
    let branches = traffic.race_branches(&route, &marker_goals(markers), lines);
    if branches.is_empty() {
        return (route, Vec::new());
    }
    let mut shortcuts = Vec::new();
    let mut main = Vec::new();
    for branch in branches {
        for (required, path) in branch.choices {
            let required = required.iter().map(|&i| markers[i]).collect();
            let leg = &route.legs[branch.legs[0]];
            let mut line = blackbox_roads::RouteBuilder::new(traffic.road_graph().0);
            line.push(leg.from, leg.to, Some(&path));
            shortcuts.push(Shortcut { required, path, legs: branch.legs.clone(), line: line.finish() });
        }
        main.extend(branch.legs.iter().map(|&leg| (leg, branch.main.clone())));
    }
    (Arc::new(traffic.splice_route(&route, &main)), shortcuts)
}

/// All prevalidated ways through legs with a fork, including the main road.
/// The grid shares these for recovery when a car ends up across the divider.
pub(super) fn alternatives(base: Option<&Route>, shortcuts: &[Shortcut]) -> Arc<[(usize, LegPath)]> {
    let Some(base) = base else { return Arc::default() };
    let mut paths = Vec::new();
    for shortcut in shortcuts {
        for &leg in &shortcut.legs {
            if !paths.iter().any(|(index, _)| *index == leg)
                && let Some(main) = base.leg_path(leg)
            {
                paths.push((leg, main));
            }
            paths.push((leg, shortcut.path.clone()));
        }
    }
    paths.into()
}

/// Evaluate each marker once per path search. A shared marker has the same
/// outcome for alternative paths using it, independent of their enumeration.
fn permits(markers: &[ShortcutMarker], skill: f32, seed: u64) -> bool {
    markers.iter().all(|m| SplitMix(seed ^ u64::from(m.key)).next_f32() < m.chance(skill))
}

/// One decision's seed. `race` differs from start to start, so a rival does not cut the same corners every time.
fn seed_of(race: u32, id: usize, leg: usize) -> u64 {
    (u64::from(race) << 32) ^ ((id as u64) << 16) ^ leg as u64 ^ 0x5A17_C0DE
}

/// Keep the racer's previous legs intact. Entering the same stretch on a
/// later lap calls for a new decision with the driver's current skill.
pub(super) fn choose(traffic: &mut TrafficWorld, race: u32, id: usize, leg: usize, shortcuts: &[Shortcut]) {
    let Some(state) = traffic.racer_mut(id) else { return };
    let skill = state.shortcut_skill();
    let seed = seed_of(race, id, leg);
    let Some(choice) = shortcuts.iter().find(|s| s.legs.contains(&leg) && permits(&s.required, skill, seed)) else {
        return;
    };
    let Some(base) = state.route.clone() else { return };
    let route = traffic.splice_route(&base, &[(leg, choice.path.clone())]);
    traffic.set_racer_route(id, Arc::new(route));
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    fn marker(key: u32, min: f32, max: f32) -> ShortcutMarker {
        ShortcutMarker { key, position: Vec3::ZERO, heading_deg: 0.0, min, max }
    }

    #[test]
    fn shortcut_decisions_are_stable_per_search_and_vary_across_laps_and_drivers() {
        let draws = |id, leg| {
            (0..32).map(|key| permits(&[marker(key, 0.4, 0.6)], 0.5, seed_of(7, id, leg))).collect::<Vec<_>>()
        };
        assert_eq!(draws(2, 0), draws(2, 0));
        assert_ne!(draws(2, 0), draws(3, 0));
        assert_ne!(draws(2, 0), draws(2, 5));
        let start =
            |race| (0..32).map(|key| permits(&[marker(key, 0.4, 0.6)], 0.5, seed_of(race, 2, 0))).collect::<Vec<_>>();
        assert_ne!(start(7), start(8), "the next start draws anew");
    }

    #[test]
    fn a_path_must_have_permission_for_every_shortcut() {
        let markers = [marker(0, 1.0, 1.0), marker(1, 0.0, 0.0)];
        for id in 0..32 {
            let seed = seed_of(9, id, 0);
            assert!(permits(&markers[..1], 1.0, seed));
            assert!(!permits(&markers[1..], 1.0, seed));
            assert!(!permits(&markers, 1.0, seed));
        }
    }

    #[test]
    fn the_skill_raises_the_share_of_racers_that_cut() {
        let count =
            |skill: f32| (0..400).filter(|&id| permits(&[marker(1, 0.1, 0.9)], skill, seed_of(3, id, 0))).count();
        let (weak, strong) = (count(0.0), count(1.0));
        assert!(weak < 100 && strong > 300, "{weak} weak, {strong} strong racers cut");
    }
}

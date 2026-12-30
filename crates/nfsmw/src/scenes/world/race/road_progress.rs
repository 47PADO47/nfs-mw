//! Race distance along the active leg, including shortcuts. See docs/specs/ai-racers-route.md, section 2.

use blackbox_race::{Course, Progress};
use blackbox_roads::{RoadNetwork, Route, RoutePoint, RouteStep};
use glam::Vec3;

use super::{route::leg_of, shortcuts::Shortcut};
use crate::scenes::world::ai::TrafficWorld;

pub(super) fn length(route: Option<&Route>, course: &Course) -> f32 {
    route.filter(|r| r.length > 0.0 && !r.steps.is_empty()).map_or_else(|| course.length(), |r| r.length)
}

/// Gate order is authoritative, even at an overpass or when the route doubles back.
pub(super) fn percent(
    traffic: Option<&TrafficWorld>,
    route: Option<&Route>,
    shortcuts: &[Shortcut],
    course: &Course,
    progress: &Progress,
    position: Vec3,
) -> Option<f32> {
    let net = traffic?.road_graph().0;
    let main = route.filter(|r| r.length > 0.0)?;
    let index = leg_of(course, progress)?;
    let leg = main.legs.get(index)?;
    let mut hit = main.locate(net, position, index..index + 1)?;
    let mut distance = along(position, hit) - leg.start;
    for shortcut in shortcuts.iter().filter(|s| s.legs.contains(&index)) {
        let branch = &shortcut.line;
        if let Some(other) = branch.locate(net, position, 0..1)
            && offset(other) < offset(hit)
        {
            hit = other;
            let shared = shared_ends(net, &main.steps[leg.steps.clone()], &branch.steps);
            distance = equivalent(along(position, hit), branch.length, leg.length, shared);
        }
    }
    // A wide gate can fire while the body centre is a few metres short.
    // Keep the projection continuous across the boundary in either direction.
    Some((leg.start + distance.clamp(-30.0, leg.length)) * 100.0 / main.length)
}

fn offset(point: RoutePoint) -> f32 {
    point.gap + 3.0 * (point.rise.abs() - 3.0).max(0.0)
}

fn along(position: Vec3, point: RoutePoint) -> f32 {
    point.distance + (position - point.position).dot(point.forward)
}

/// The two paths share their approaches to the fork and their exits from it.
/// Scale the part between those points, keeping metres on the common roads.
pub(super) fn shared_ends(net: &RoadNetwork, main: &[RouteStep], branch: &[RouteStep]) -> (f32, f32) {
    let same = |(a, b): &(&RouteStep, &RouteStep)| {
        a.segment == b.segment && a.node_ind == b.node_ind && a.from_t == b.from_t && a.to_t == b.to_t
    };
    let n = main.iter().zip(branch).take_while(same).count();
    let prefix = branch[..n].iter().map(|s| s.length(net)).sum();
    let suffix =
        main[n..].iter().rev().zip(branch[n..].iter().rev()).take_while(same).map(|(_, s)| s.length(net)).sum();
    (prefix, suffix)
}

pub(super) fn equivalent(at: f32, branch: f32, main: f32, (prefix, suffix): (f32, f32)) -> f32 {
    let span = branch - prefix - suffix;
    if at <= prefix || span <= 0.0 {
        return at;
    }
    let fraction = ((at - prefix) / span).min(1.0);
    at + fraction * (main - branch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::world::race::test_roads;

    #[test]
    fn shortcut_distance_agrees_at_the_fork_and_rejoin() {
        let map = |at| equivalent(at, 85.0, 125.0, (25.0, 20.0));
        assert_eq!(map(18.0), 18.0);
        assert_eq!(map(25.0), 25.0);
        assert_eq!(map(45.0), 65.0);
        assert_eq!(map(65.0), 105.0);
        assert_eq!(map(80.0), 120.0);
    }

    #[test]
    fn next_gate_progress_uses_the_continuous_road_even_after_early_contact() {
        let traffic = TrafficWorld::new(test_roads::network());
        let (net, index) = traffic.road_graph();
        let road = test_roads::route(net, index);
        let gate = |z| blackbox_race::Gate::new(Vec3::Z * z, Vec3::Z, Vec3::Y, [1.0, 10.0, 10.0]);
        let course = Course::new(Vec3::ZERO, vec![gate(150.0)], Some(gate(190.0)), 1);
        let position = Vec3::Z * 148.0;
        for reached in [0, 1] {
            let progress = Progress { reached, ..Default::default() };
            let pct = percent(Some(&traffic), Some(&road), &[], &course, &progress, position).unwrap();
            assert!((pct - 143.0 * 100.0 / 185.0).abs() < 0.01, "{pct}");
        }
        assert_eq!(length(None, &course), 190.0);
        assert!((length(Some(&road), &course) - 185.0).abs() < 0.01);
    }
}

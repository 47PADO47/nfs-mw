//! A racer on its route (`blackbox_roads::Route`): which road its navigator follows when it searches again. Instead of
//! the shortest road to the next gate, the racer follows the race's route (with the shortcuts it rolled for), so it
//! drives the white line through the barriers and over the bridges the route takes.
//! Spec: `docs/specs/ai-racers-route.md` section 2.

use blackbox_roads::{PathType, RoadNav, RoadNetwork, Route, SegmentIndex};
use glam::Vec3;

/// How far from the route, on the ground and up or down, a racer may be and still join it where it is.
const JOIN_GAP: f32 = 12.0;
const JOIN_RISE: f32 = 3.0;
/// How far along the route past its nearest point a racer off the route aims to join it again.
const REJOIN_AHEAD: f32 = 80.0;

/// An off-path search put the car on another road. If that road also leads
/// through this gate, take it to the merge instead of trying to cross back.
pub(super) fn recover_branch(
    net: &RoadNetwork,
    route: &Route,
    leg: usize,
    alternatives: &[(usize, blackbox_roads::LegPath)],
    segment: u16,
) -> Option<Route> {
    let current = route.legs.get(leg)?;
    if route.steps[current.steps.clone()].iter().any(|step| step.segment == segment) {
        return None;
    }
    let branch = alternatives.iter().find(|(index, path)| *index == leg && path.segments.contains(&segment))?;
    Some(route.spliced(net, std::slice::from_ref(branch)))
}

/// How a racer took up its route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Follow {
    /// Its navigator was on the route already: it follows on from there.
    Window,
    /// It was near the route: its navigator is put on the nearest point and follows on.
    Located,
    /// It was off the route: a path to a point of the route ahead of it.
    Rejoin,
}

/// Points `nav` along `route` for a racer on leg `leg` whose car is at `position`. `None` when the leg has no road
/// (the caller searches its way to the gate, as before).
pub fn follow_route(
    (net, index): (&RoadNetwork, &SegmentIndex),
    route: &Route,
    leg: usize,
    nav: &mut RoadNav,
    position: Vec3,
    grid: bool,
) -> Option<Follow> {
    let current = route.legs.get(leg).filter(|l| !l.missing())?;
    let window = route.window(leg);
    let goal = route.window_goal(leg);
    // Retain the current traversal occurrence when the window revisits the same road. A fresh locate/search still
    // uses the full window; a periodic refresh must not rewind an already consumed prefix.
    if nav.path_type == PathType::RaceRoute
        && nav.goal == goal
        && !nav.path.is_empty()
        && window.ends_with(&nav.path)
        && let Some(at) = nav.path.iter().position(|&segment| segment == nav.segment)
    {
        nav.follow(net, nav.path[at..].to_vec(), goal, PathType::RaceRoute);
        return Some(Follow::Window);
    }
    if let Some(at) = window.iter().position(|&s| s == nav.segment) {
        nav.follow(net, window[at..].to_vec(), goal, PathType::RaceRoute);
        return Some(Follow::Window);
    }
    let nearest = route.locate(net, position, leg..leg + 2);
    // A refresh may plan a return. Only the off-path check may move a running cursor to another road.
    if grid && let Some(point) = nearest.filter(|p| p.gap <= JOIN_GAP && p.rise.abs() <= JOIN_RISE) {
        let step = route.steps[point.step];
        let along = (point.distance - step.start) / net.segment(step.segment).length.max(1e-3) + step.from_t;
        let stored = if step.node_ind == 1 { along } else { 1.0 - along };
        let trail = nav.trail().is_some();
        nav.init_at_segment(net, step.segment, stored.clamp(0.0, 1.0), position, point.forward, false);
        // Seated in a valid lane, keeping the car's lateral position (`ai-road-network.md` §3).
        let _ = nav.snap_offset_at(net, position);
        if trail {
            nav.enable_trail(net);
        }
        let at = window.iter().position(|&s| s == step.segment).unwrap_or(0);
        nav.follow(net, window[at..].to_vec(), goal, PathType::RaceRoute);
        return Some(Follow::Located);
    }
    let from = nearest.map_or(current.start, |p| p.distance);
    let (aim, forward) = route.point_at(net, from + REJOIN_AHEAD)?;
    nav.find_path_to(net, index, aim, Some(forward), PathType::Racer);
    Some(Follow::Rejoin)
}

#[cfg(test)]
mod tests {
    use blackbox_roads::{LaneType, LegPath, NavKind, RouteBuilder, SegmentFilter};

    use super::*;
    use crate::scenes::world::race::test_roads::{goal, network, route};

    fn nav_on(net: &RoadNetwork, segment: u16, t: f32, heading: Vec3) -> RoadNav {
        let mut nav = RoadNav::new(NavKind::Direction, LaneType::Racing, SegmentFilter::default());
        let at = blackbox_roads::centre_line(net, segment, 1).position(t);
        nav.init_at_segment(net, segment, t, at, heading, false);
        nav
    }

    #[test]
    fn a_car_on_the_other_branch_continues_to_the_merge_and_keeps_the_next_leg() {
        let mut net = network();
        let other = net.segments.len() as u16;
        net.segments.push(net.segments[0].clone());
        net.nodes[0].segments.push(other);
        net.nodes[1].segments.push(other);
        let mut builder = RouteBuilder::new(&net);
        let mut path = LegPath { segments: vec![0, 1], from_t: 0.1, goal: (1, 0.4) };
        builder.push(goal(10.0), goal(140.0), Some(&path));
        builder.push(goal(140.0), goal(190.0), Some(&LegPath { segments: vec![1], from_t: 0.4, goal: (1, 0.9) }));
        let route = builder.finish();
        path.segments[0] = other;
        let ways = [(0, path)];
        let recovered = recover_branch(&net, &route, 0, &ways, other).unwrap();
        assert_eq!(recovered.leg_path(0).unwrap().segments, [other, 1]);
        assert_eq!(recovered.leg_path(1).unwrap().segments, [1]);
        assert_eq!(route.leg_path(0).unwrap().segments, [0, 1]);
        assert!(recover_branch(&net, &route, 0, &ways, 1).is_none());
        assert!(recover_branch(&net, &route, 0, &ways, 2).is_none());
        assert!(recover_branch(&net, &route, 1, &ways, other).is_none());
    }

    #[test]
    fn a_path_that_revisits_a_road_advances_to_its_later_successor() {
        let net = network();
        let mut nav = nav_on(&net, 0, 0.2, Vec3::Z);
        nav.follow(&net, vec![0, 1, 0, 2], Some((2, 0.9)), PathType::RaceRoute);
        nav.advance(&net, 520.0, Vec3::X, &mut blackbox_roads::SplitMix(1));
        assert_eq!(nav.segment, 2, "the second visit to segment 0 must lead to 2, not back to 1");
        assert_eq!(nav.path, [2]);
    }

    #[test]
    fn refreshing_a_route_does_not_rewind_a_revisited_road() {
        let net = network();
        let index = SegmentIndex::build(&net);
        let mut builder = RouteBuilder::new(&net);
        let path = LegPath { segments: vec![0, 1, 0, 2], from_t: 0.2, goal: (2, 0.9) };
        builder.push(goal(20.0), goal(100.0), Some(&path));
        let route = builder.finish();
        let mut nav = nav_on(&net, 0, 0.2, Vec3::Z);
        follow_route((&net, &index), &route, 0, &mut nav, Vec3::new(0.0, 0.0, 20.0), false);
        nav.advance(&net, 360.0, Vec3::Z, &mut blackbox_roads::SplitMix(1));
        assert_eq!(nav.segment, 0, "the cursor has returned to the first road");
        assert_eq!(nav.path, [0, 2]);
        let position = nav.position;
        follow_route((&net, &index), &route, 0, &mut nav, position, false);
        assert_eq!(nav.path, [0, 2], "refresh keeps the later exit");
    }

    #[test]
    fn a_navigator_on_the_route_follows_the_window_from_its_segment() {
        let net = network();
        let index = SegmentIndex::build(&net);
        let route = route(&net, &index);
        let mut nav = nav_on(&net, 0, 0.5, Vec3::Z);
        let follow = follow_route((&net, &index), &route, 0, &mut nav, Vec3::new(1.0, 0.0, 40.0), false);
        assert_eq!(follow, Some(Follow::Window));
        assert_eq!(nav.path, vec![0, 1]);
        assert_eq!(nav.path_type, PathType::RaceRoute);
        let mut later = nav_on(&net, 1, 0.6, Vec3::Z);
        follow_route((&net, &index), &route, 1, &mut later, Vec3::new(1.0, 0.0, 160.0), false);
        assert_eq!(later.path, vec![1], "the last leg's window");
    }

    #[test]
    fn a_navigator_turned_the_wrong_way_on_the_route_turns_round() {
        let net = network();
        let index = SegmentIndex::build(&net);
        let route = route(&net, &index);
        let mut nav = nav_on(&net, 0, 0.5, Vec3::NEG_Z);
        assert_eq!(nav.node_ind, 0);
        follow_route((&net, &index), &route, 0, &mut nav, Vec3::new(1.0, 0.0, 50.0), false);
        assert_eq!(nav.node_ind, 1, "it heads along the route again");
    }

    #[test]
    fn a_racer_beside_the_route_joins_it_on_the_grid() {
        let net = network();
        let index = SegmentIndex::build(&net);
        let route = route(&net, &index);
        // The navigator looks down the side street; the car is still on the main road, 8 m beside its centre.
        let mut nav = nav_on(&net, 2, 0.1, Vec3::X);
        let follow = follow_route((&net, &index), &route, 0, &mut nav, Vec3::new(8.0, 0.0, 90.0), true);
        assert_eq!(follow, Some(Follow::Located));
        assert_eq!((nav.segment, nav.node_ind), (0, 1));
        assert_eq!(nav.path, vec![0, 1]);
    }

    #[test]
    fn a_refresh_beside_the_route_keeps_the_current_road_and_trail() {
        let net = network();
        let index = SegmentIndex::build(&net);
        let route = route(&net, &index);
        let mut nav = nav_on(&net, 2, 0.1, Vec3::X);
        nav.enable_trail(&net);
        let at = Vec3::new(8.0, 0.0, 90.0);
        let follow = follow_route((&net, &index), &route, 0, &mut nav, at, false);
        assert_eq!(follow, Some(Follow::Rejoin));
        assert_eq!(nav.segment, 2);
        assert!(nav.trail().is_some());
    }

    #[test]
    fn a_racer_far_from_the_route_finds_its_way_back_ahead() {
        let net = network();
        let index = SegmentIndex::build(&net);
        let route = route(&net, &index);
        let mut nav = nav_on(&net, 2, 0.6, Vec3::X);
        let follow = follow_route((&net, &index), &route, 0, &mut nav, Vec3::new(60.0, 0.0, 100.0), false);
        assert_eq!(follow, Some(Follow::Rejoin));
        assert_eq!(nav.path.last(), Some(&1), "a path back to the route ahead");
        assert_eq!(nav.path_type, PathType::Racer);
    }

    #[test]
    fn a_missing_leg_leaves_the_search_to_the_caller() {
        let net = network();
        let index = SegmentIndex::build(&net);
        let mut builder = RouteBuilder::new(&net);
        builder.push(goal(5.0), goal(150.0), None);
        let route = builder.finish();
        let mut nav = nav_on(&net, 0, 0.5, Vec3::Z);
        assert_eq!(follow_route((&net, &index), &route, 0, &mut nav, Vec3::ZERO, false), None);
        assert_eq!(follow_route((&net, &index), &route, 5, &mut nav, Vec3::ZERO, false), None, "no such leg");
    }
}

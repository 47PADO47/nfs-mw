//! The guide stays on the main road. Time both roads on the same scale.
//! The last gate decides a sprint even if a driver skipped a waypoint.
use super::super::{
    road_progress::{equivalent, shared_ends},
    shortcuts::Shortcut,
};
use super::*;
use blackbox_roads::{PathState, PathType, RoadNetwork, RoutePoint};

pub(super) fn wrong_level(gap: f32, rise: f32) -> bool {
    gap < 55. && rise.abs() >= 6.
}

#[test]
fn road_run_separates_bridge_decks_from_lateral_detours() {
    assert!(wrong_level(23., 9.6));
    assert!(wrong_level(2., -8.));
    assert!(!wrong_level(30., 2.));
    assert!(!wrong_level(150., 10.));
}

pub(super) fn locate(net: &RoadNetwork, route: &Route, options: &[Shortcut], p: Vec3, i: usize) -> Option<RoutePoint> {
    let span = &route.legs[i];
    let mut hit = route.locate(net, p, i..i + 1)?;
    let offset = |h: RoutePoint| h.gap + 3. * (h.rise.abs() - 3.).max(0.);
    for road in options.iter().filter(|s| s.legs.contains(&i)) {
        let line = &road.line;
        let Some(mut other) = line.locate(net, p, 0..1) else { continue };
        if offset(other) >= offset(hit) {
            continue;
        }
        let shared = shared_ends(net, &route.steps[span.steps.clone()], &line.steps);
        other.distance = span.start + equivalent(other.distance, line.length, span.length, shared);
        other.leg = i;
        hit = other;
    }
    Some(hit)
}

/// Away from the marked roads, count the change in road distance to the
/// destination. Do not hand out the whole gain from a very short path at
/// the first fork, especially on a route that crosses itself.
#[derive(Default)]
pub(super) struct Detour {
    next: f32,
    left: Option<f32>,
    progress: f32,
    travelled: f32,
}

impl Detour {
    pub(super) fn follow(
        &mut self,
        traffic: &TrafficWorld,
        route: &Route,
        from: Vec3,
        p: Vec3,
        time: f32,
        hit: &mut RoutePoint,
    ) {
        if hit.gap < 32. && hit.rise.abs() < 6. {
            *self = Self { progress: hit.distance, ..Self::default() };
            return;
        }
        let moved = p.distance(from);
        self.travelled += moved;
        if time >= self.next {
            self.next = time + 0.4;
            let (net, index) = traffic.road_graph();
            let mut nav =
                RoadNav::new(NavKind::Path, LaneType::Racing, SegmentFilter { open: true, ..Default::default() });
            let goal = route.legs.last().expect("nonempty course").to.position;
            if nav.init_at_point(net, index, p, (p - from).normalize_or_zero(), true)
                && nav.position.distance(p) < 38.
                && nav.find_path_to(net, index, goal, None, PathType::Gps) == PathState::Full
            {
                let left = nav.distance_remaining(net);
                if let Some(old) = self.left {
                    let change = (old - left).clamp(-self.travelled, self.travelled);
                    self.progress = (self.progress + change).clamp(0., (route.length - 1.).max(0.));
                }
                self.left = Some(left);
            }
            self.travelled = 0.;
        }
        if self.left.is_some() {
            hit.distance = self.progress;
        }
    }
}

/// A finish requires real movement through the line. A relocation or a
/// stationary car on the line cannot generate a crossing. Interpolate the
/// time within the frame so a close finish isn't decided by seat order.
pub(super) fn crossing(gate: Gate, from: Vec3, to: Vec3) -> Option<f32> {
    if from.distance(to) > super::super::route::MAX_MOVE {
        return None;
    }
    let a = gate.local(from);
    let b = gate.local(to);
    if a.x * b.x > 0. || (b.x - a.x).abs() < 0.0001 || a.x == 0. {
        return None;
    }
    let fraction = a.x / (a.x - b.x);
    let at = a.lerp(b, fraction);
    (at.y.abs() <= gate.half.y && at.z.abs() <= gate.half.z).then_some(fraction)
}

#[test]
fn road_run_finish_uses_the_line_and_ignores_jumps_and_parked_cars() {
    let gate = Gate::new(Vec3::ZERO, Vec3::Z, Vec3::Y, [5., 52., 10.]);
    assert_eq!(crossing(gate, Vec3::ZERO, Vec3::ZERO), None);
    assert_eq!(crossing(gate, -Vec3::Z * 80., Vec3::Z), None);
    assert_eq!(crossing(gate, -Vec3::Z, Vec3::Z * 3.), Some(0.25));
    assert_eq!(crossing(gate, Vec3::Z, -Vec3::Z), Some(0.5));
    assert_eq!(crossing(gate, Vec3::new(0., 12., -1.), Vec3::new(0., 12., 1.)), None);
}

/// Reproject a recorded drive using the fixed-leg and alternate-road rules.
/// This checks the player's path without running physics or writing a profile.
#[cfg(test)]
impl WorldScene {
    pub(in crate::scenes::world) fn check_road_detour(&mut self, log: &str) {
        let mut rows = log.lines().map(|s| serde_json::from_str::<serde_json::Value>(s).unwrap());
        let header = rows.next().unwrap();
        let physical = |v: &serde_json::Value| {
            Vec3::from(space::to_physics(Vec3::from_array(serde_json::from_value(v.clone()).unwrap())))
        };
        let start = physical(&header["start"]);
        let heading = header["heading"].as_f64().unwrap() as f32;
        let origin = Goal { position: start, forward: Vec3::new(-heading.sin(), 0., heading.cos()) };
        let mut request = RoadOrder::new(order::START);
        request.meters = std::env::var("NFSMW_ROAD_TRIAL_METERS").unwrap().parse().unwrap();
        request.avoid = [[4800., 930., 200.], [2755., 2195., 150.]];
        let raw = Arc::new(self.trial_route(&request, origin).unwrap());
        let (route, choices) = self.main_road(raw.clone(), &request);
        println!("detour: base={} displayed={} branches={}", raw.length, route.length, choices.len());
        assert!(route.length <= 1.15 * raw.length);
        assert!((raw.length - header["meters"].as_f64().unwrap() as f32).abs() < 2.);
        let traffic = self.traffic.as_ref().unwrap();
        let net = traffic.road_graph().0;
        let mut detour = Detour::default();
        let mut wrong = None;
        let mut former_leg = None;
        let mut last = start;
        let mut away_since = None;
        let mut old_end = 0.;
        let mut new_end = 0.;
        let mut time = 0.;
        let mut distance = 0.;
        for row in rows.filter(|r| r["player"].is_array()) {
            let p = physical(&row["player"]);
            let leg = row["leg"][0].as_u64().unwrap() as usize;
            time = row["seconds"].as_f64().unwrap() as f32;
            let ai = physical(&row["opponent"]);
            let other = row["leg"][1].as_u64().unwrap() as usize;
            let rival = raw.locate(net, ai, other..other + 1).unwrap();
            if former_leg != Some(other) {
                let steps = &raw.steps[raw.legs[other].steps.clone()];
                println!("plan {other} {:?}", steps.iter().map(|s| s.segment).collect::<Vec<_>>());
                former_leg = Some(other);
            }
            if wrong != Some(wrong_level(rival.gap, rival.rise)) {
                wrong = Some(wrong_level(rival.gap, rival.rise));
                println!(
                    "level {time:.2} at {ai:?}, planned {}, gap {:.1}, rise {:.1}, wrong={wrong:?}",
                    raw.steps[rival.step].segment, rival.gap, rival.rise
                );
            }
            let old = raw.locate(net, p, leg..leg + 1).unwrap();
            let mut hit = locate(net, &route, &choices, p, leg).unwrap();
            if wrong_level(hit.gap, hit.rise) {
                hit.distance = hit.distance.min(distance);
            }
            if !wrong_level(hit.gap, hit.rise) {
                detour.follow(traffic, &route, last, p, time, &mut hit);
            }
            if old.gap.max(old.rise.abs()) <= 110. {
                away_since = None;
            }
            if old.gap.max(old.rise.abs()) > 110. && away_since.is_none() {
                away_since = Some(time);
                old_end = old.distance;
                new_end = hit.distance;
            }
            last = p;
            distance = hit.distance;
        }
        let since = away_since.expect("drive ended off the original leg");
        println!(
            "detour: outside at {since:.2} s, last sample {time:.2} s, original {old_end:.1}, new {new_end:.1} to {distance:.1}"
        );
        assert!(time - since > 6.8 && distance > new_end + 100.);
    }
}

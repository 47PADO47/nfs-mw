//! Long runs use road waypoints. The two drivers advance independently, with GPS following the player.
use super::super::catch_up::{Context, Glue, Sample};
use super::*;

pub(super) struct Leg {
    pub route: Arc<Route>,
    glue: Glue,
    pub(super) sample: Sample,
    gates: Vec<Gate>,
    index: [usize; 2],
    last: [Vec3; 2],
    time: f32,
    pub(super) trace: Option<trace::Trace>,
    finish: [Option<f32>; 2],
    base_boost: f32,
}

/// Follow the straighter exit first. On a closed district boundary, try different turns on the way there.
fn markers(t: &TrafficWorld, start: Goal, meters: f32, turn: f32) -> Vec<Gate> {
    let (net, index) = t.road_graph();
    let open = SegmentFilter { open: true, ..Default::default() };
    let mut nav = RoadNav::new(NavKind::Direction, LaneType::Racing, open);
    if !nav.init_at_point(net, index, start.position, start.forward, true) {
        return vec![];
    }
    let pieces = (meters / 1250.).ceil();
    let mut gates = Vec::new();
    let mut rng = SplitMix(0);
    for _ in 0..pieces as usize {
        let mut left = meters / pieces;
        while left > 0. {
            let prev = nav.forward;
            let toward = prev + turn * prev.cross(Vec3::Y);
            nav.advance(net, left.min(35.), toward, &mut rng);
            if nav.dead_end || prev.dot(nav.forward) < -0.5 || !open.allows(net.segment(nav.segment)) {
                return gates;
            }
            left -= 35.;
        }
        gates.push(Gate::new(nav.position, nav.forward, Vec3::Y, [5., 52., 10.]));
    }
    gates
}

/// A sharp fork at freeway speed can strand either driver. Prefer a flowing
/// alternative of comparable length. Never adjust the route after the start.
fn route_cost(route: &Route, net: &blackbox_roads::RoadNetwork, order: &RoadOrder) -> f32 {
    let meters = order.meters;
    let mut cost = (meters - route.length).abs() / meters;
    let mut avoid = order.avoid;
    let mut previous = None::<Vec3>;
    for distance in (0..route.length as u32).step_by(50) {
        if let Some((point, forward)) = route.point_at(net, distance as f32) {
            let at = space::to_render(point.to_array());
            for [x, y, radius] in &mut avoid {
                if *radius > 0. && (at.x - *x).hypot(at.y - *y) < *radius {
                    // One penalty per area. Keep the route as a fallback if there is no way around it.
                    cost += 10.;
                    *radius = 0.;
                }
            }
            if let Some(last) = previous {
                cost += (0.65 - last.dot(forward)).max(0.);
            }
            previous = Some(forward);
        }
    }
    cost
}

impl Leg {
    fn aim(&self, seat: usize) -> Vec3 {
        let gate = self.gates[self.index[seat]];
        gate.centre + gate.forward * 40.
    }

    pub(super) fn observe(&mut self, scene: &WorldScene, s: &mut RoadState, positions: [Vec3; 2]) -> Option<()> {
        let net = scene.traffic.as_ref()?.road_graph().0;
        self.time += s.dt;
        s.length = self.route.length;
        let before = self.finish;
        for (seat, p) in positions.into_iter().enumerate() {
            let moved = p.distance(self.last[seat]);
            if moved > super::super::route::MAX_MOVE && seat == 0 {
                return None;
            }
            let i = self.index[seat];
            // The navigator looks through the gate slightly early. Keep measuring
            // on the incoming road until the car actually passes the seam.
            let mut hit = self.route.locate(net, p, i..i + 1)?;
            if i > 0
                && hit.distance <= self.route.legs[i].start + 1.
                && let Some(prev) = self.route.locate(net, p, i - 1..i)
                && prev.distance >= self.route.legs[i].start - 40.
                && prev.gap < hit.gap
            {
                hit = prev;
            }
            let end = &self.route.legs[i];
            let touched = moved <= super::super::route::MAX_MOVE && self.gates[i].touches(self.last[seat], p);
            if i + 1 == self.gates.len() {
                if touched {
                    self.finish[seat].get_or_insert(self.time);
                }
            } else if touched
                || (hit.distance > end.start + end.length - 35. && hit.gap < 36. && hit.rise.abs() < 6.)
                || (hit.distance > end.start + end.length - 220.
                    && self
                        .route
                        .locate(net, p, i + 1..i + 2)
                        .is_some_and(|next| next.gap < 15. && next.rise.abs() < 5. && next.gap + 12. < hit.gap))
            {
                self.index[seat] += 1;
            }
            self.last[seat] = p;
            s.progress[seat] = hit.distance;
            s.deviation[seat] = hit.gap.max(hit.rise.abs());
        }
        self.sample.player = s.progress[0] * 100. / s.length;
        self.sample.rival = s.progress[1] * 100. / s.length;
        s.crossed = match self.finish {
            [Some(a), Some(b)] if a > b => 2,
            [Some(_), _] => 1,
            [_, Some(_)] => 2,
            _ => 0,
        };
        if let Some(trace) = &mut self.trace {
            trace.sample(scene, self.time, s, self.finish, self.index, before != self.finish);
        }
        (self.time < 600.).then_some(())
    }

    /// Timing the second car doesn't delay the result or issue another payment.
    pub(super) fn pending_finish(&self) -> bool {
        self.finish.contains(&None) && self.finish.iter().flatten().any(|t| self.time - t < 20.)
    }

    pub(super) fn opponent_racing(&self) -> bool {
        self.finish[1].is_none() && self.pending_finish()
    }

    pub(super) fn steer(&self, scene: &mut WorldScene) -> Option<()> {
        let driver = scene.traffic.as_mut()?.racer_mut(SLOT)?;
        driver.set_goal(Some(self.aim(1)));
        driver.set_leg(Some(self.index[1]));
        Some(())
    }
}

impl WorldScene {
    #[cfg(test)]
    pub(in crate::scenes::world) fn trial_point(&self, distance: f32) -> Option<(Vec3, Vec3)> {
        let run = self.race_mods.run.as_ref()?;
        let route = &run.leg.as_ref()?.route;
        let net = self.traffic.as_ref()?.road_graph().0;
        let (p, fwd) = route.point_at(net, distance)?;
        Some((p + fwd * (distance - route.length).max(0.), fwd))
    }

    pub(in crate::scenes::world::race) fn road_aim(&self, skill: f32) -> Option<crate::scenes::world::ai::RaceAim> {
        let leg = self.race_mods.run.as_ref()?.leg.as_ref()?;
        Some(crate::scenes::world::ai::RaceAim {
            goal: Some(leg.aim(0)),
            leg: Some(leg.index[0]),
            route: Some(leg.route.clone()),
            skill,
        })
    }

    pub(in crate::scenes::world::race) fn road_glue(&mut self) {
        let Some(leg) = self.race_mods.run.as_mut().and_then(|r| r.leg.as_mut()) else { return };
        if let Some(t) = self.traffic.as_mut() {
            let ramp = (leg.time / 5.).min(1.);
            leg.glue.drive(t, SLOT, leg.sample, leg.base_boost * ramp);
        }
    }

    pub(super) fn road_leg(&mut self, order: &RoadOrder, rating: f32) -> Option<Leg> {
        let meters = order.meters;
        let start = pose(self)?;
        let t = self.traffic.as_mut()?;
        let (_, rival, _) = t.racers().find(|r| r.0 == SLOT)?;
        let lines = self.scenery_groups.active_barriers(t.track_barriers());
        let open = SegmentFilter { open: true, ..Default::default() };
        let mut best = None;
        let mut lowest_cost = f32::INFINITY;
        for turn in [0., 0.55, -0.55, 1.2, -1.2, 0.28, -0.28] {
            let gates = markers(t, start, meters, turn);
            if gates.is_empty() {
                continue;
            }
            let route = t.build_race_route(start, &gates, &lines);
            // The event search temporarily opens roads. Restore the district closures before
            // accepting any leg or letting GPS and traffic use the graph again.
            t.mark_road_barriers(lines.clone(), false);
            let graph = t.road_graph().0;
            if route.length < meters * 0.70
                || route.length > meters * 1.25
                || route.legs.len() != gates.len()
                || route.legs.iter().any(|l| l.missing() || l.length < 300. || l.length > 1800.)
                || route.steps.iter().any(|p| !open.allows(graph.segment(p.segment)))
            {
                continue;
            }
            let cost = route_cost(&route, graph, order);
            if cost < lowest_cost {
                lowest_cost = cost;
                best = Some((gates, route));
            }
            if lowest_cost <= 0.1 {
                break;
            }
        }
        let (gates, route) = best?;
        let route = Arc::new(route);
        t.set_racer_route(SLOT, route.clone());
        let adaptive = self.career.handle.with(|c| c.settings.adaptive_difficulty()).unwrap_or_default();
        let phase = t.race_catch_up_phases(2)[SLOT];
        let glue = Glue::new(Context::Career { adaptive, boss: false }).with_phase(phase);
        Some(Leg {
            sample: Sample {
                length: route.length,
                rating,
                player: 0.,
                rival: 0.,
                speed_trap: false,
                enabled: true,
                strength: [0.; 2],
            },
            glue,
            route,
            gates,
            index: [0; 2],
            last: [start.position, rival],
            time: 0.,
            trace: None,
            finish: [None; 2],
            base_boost: order.base_boost,
        })
    }
}

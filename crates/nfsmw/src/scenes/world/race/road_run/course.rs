//! Long runs use road waypoints. The two drivers advance independently, with GPS following the player.
use super::super::catch_up::{Context, Glue, Sample};
use super::*;

pub(super) struct Leg {
    pub route: Arc<Route>,
    glue: Glue,
    pub(super) sample: Sample,
    gates: Vec<Gate>,
    pub(super) index: [usize; 2],
    pub(super) last: [Vec3; 2],
    pub(super) time: f32,
    pub(super) rolling_dt: f32,
    pub(super) trace: Option<trace::Trace>,
    pub(super) finish: [Option<f32>; 2],
    base_boost: f32,
    choices: Vec<super::super::shortcuts::Shortcut>,
    detour: progress::Detour,
    pub(super) recovery: recovery::Watch,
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
    let mut avoid = [order.avoid[0], order.avoid[1], order.extra_avoid];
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
    fn reset_distance(&self) -> f32 {
        (self.sample.player * 0.01 * self.route.length - 8.).max(0.)
    }

    fn aim(&self, seat: usize) -> Vec3 {
        let gate = self.gates[self.index[seat]];
        gate.centre + gate.forward * 40.
    }

    pub(super) fn observe(&mut self, scene: &WorldScene, s: &mut RoadState, positions: [Vec3; 2]) -> Option<()> {
        let traffic = scene.traffic.as_ref()?;
        let net = traffic.road_graph().0;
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
            let mut hit = progress::locate(net, &self.route, &self.choices, p, i)?;
            if i > 0
                && hit.distance <= self.route.legs[i].start + 1.
                && let Some(prev) = progress::locate(net, &self.route, &self.choices, p, i - 1)
                && prev.distance >= self.route.legs[i].start - 40.
                && prev.gap < hit.gap
            {
                hit = prev;
            }
            let end = &self.route.legs[i];
            let touched = moved <= super::super::route::MAX_MOVE && self.gates[i].touches(self.last[seat], p);
            if i + 1 < self.gates.len()
                && (touched || (hit.distance > end.start + end.length - 35. && hit.gap < 36. && hit.rise.abs() < 6.))
            {
                self.index[seat] += 1;
            }
            // A legal alternate can bypass the internal gate entirely. Prefer
            // the active road at crossings and reject roads on another deck.
            if (hit.gap > 26. || hit.rise.abs() >= 6.)
                && i + 1 < self.gates.len()
                && let Some(next) = self.route.locate(net, p, i + 1..self.gates.len())
                && next.gap < 20.
                && next.rise.abs() < 5.
                && (next.gap + 12. < hit.gap || hit.rise.abs() >= 6.)
                && (p - self.last[seat]).dot(next.forward) > 0.
            {
                self.index[seat] = next.leg;
                hit = next;
            }
            if progress::wrong_level(hit.gap, hit.rise) {
                s.wrong_level |= 1 << seat;
                let last = [self.sample.player, self.sample.rival][seat];
                hit.distance = hit.distance.min(last * 0.01 * s.length);
            }
            if seat == 0 && s.wrong_level & 1 == 0 {
                self.detour.follow(traffic, &self.route, self.last[seat], p, self.time, &mut hit);
            }
            if let Some(fraction) = progress::crossing(*self.gates.last()?, self.last[seat], p) {
                self.finish[seat].get_or_insert(self.time - (1. - fraction) * s.dt);
                hit.distance = s.length;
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
    /// Rejoin the same stretch even at a crossing or under a bridge. Back up
    /// by the usual trail distance so a reset cannot advance the player.
    pub(in crate::scenes::world) fn road_run_reset_spot(&self) -> Option<Spawn> {
        let leg = self.race_mods.run.as_ref()?.leg.as_ref()?;
        self.players.lead()?.pending_reset()?;
        let traffic = self.traffic.as_ref()?;
        let distance = leg.reset_distance();
        let (near, _) = leg.route.point_at(traffic.road_graph().0, distance)?;
        let (at, forward) = traffic.race_reset_spot(&leg.route, leg.route.leg_at(distance), &[], near)?;
        let facing = space::to_render(forward.to_array());
        Some(Spawn { position: space::to_render(at.to_array()), heading: facing.y.atan2(facing.x) })
    }

    /// Start a fresh movement sample after a successful reset. Never sweep a
    /// gate along the jump. Ordinary teleports still cancel the run.
    pub(in crate::scenes::world) fn road_run_reset_placed(&mut self, position: Vec3) {
        let Some(run) = self.race_mods.run.as_mut() else { return };
        let Some(leg) = run.leg.as_mut() else { return };
        leg.detour = Default::default();
        leg.last[0] = Vec3::from(space::to_physics(position));
        leg.index[0] = leg.route.leg_at(leg.reset_distance());
    }

    #[cfg(test)]
    pub(in crate::scenes::world) fn trial_route(&mut self, order: &RoadOrder, start: Goal) -> Option<Route> {
        let (_, fastest) = self.road_course(order, start)?;
        if order.blocked == [[0; 2]; 3] {
            return Some(fastest);
        }
        let (displayed, branches) = self.main_road(Arc::new(fastest), order);
        println!("map {} m, {} alternate roads", displayed.length, branches.len());
        Some((*displayed).clone())
    }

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

    pub(in crate::scenes::world::race) fn road_glue(&mut self, dt: f32) {
        let Some(run) = self.race_mods.run.as_mut() else { return };
        let Some(leg) = run.leg.as_mut() else { return };
        leg.rolling_dt += dt;
        if !run.roll.ready() {
            return;
        }
        if let Some(t) = self.traffic.as_mut() {
            leg.recovery.tick(dt);
            if let Some(trace) = &mut leg.trace {
                trace.sim_seconds += dt;
            }
            let ramp = (leg.time / 5.).min(1.);
            leg.glue.drive(t, SLOT, leg.sample, leg.base_boost * ramp);
        }
    }

    pub(super) fn road_course(&mut self, order: &RoadOrder, start: Goal) -> Option<(Vec<Gate>, Route)> {
        let meters = order.meters;
        let t = self.traffic.as_mut()?;
        let lines = self.scenery_groups.active_barriers(t.track_barriers());
        let open = SegmentFilter { open: true, ..Default::default() };
        let mut best = None;
        let mut lowest_cost = f32::INFINITY;
        let mut best_bends = 0;
        for (index, turn) in [0., 0.55, -0.55, 1.2, -1.2, 0.28, -0.28, 0.12, -0.12, 0.85, -0.85].into_iter().enumerate()
        {
            if index >= 7 && best_bends == 0 {
                break;
            }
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
                || route.steps.iter().any(|p| blocked(order, p.segment, p.node_ind))
            {
                continue;
            }
            let bends = if order.turn_penalty > 0. { super::bends::turns(graph, &route) } else { 0 };
            let cost = route_cost(&route, graph, order) + order.turn_penalty * bends as f32;
            if cost < lowest_cost {
                best_bends = bends;
                lowest_cost = cost;
                best = Some((gates, route));
            }
            if lowest_cost <= 0.1 {
                break;
            }
        }
        best
    }

    /// Open-road runs don't own an event's marker list. Use the installed
    /// shortcut markers and the same branch search as the race grid.
    pub(super) fn main_road(
        &self,
        fastest: Arc<Route>,
        order: &RoadOrder,
    ) -> (Arc<Route>, Vec<super::super::shortcuts::Shortcut>) {
        let Some(t) = self.traffic.as_ref() else { return (fastest, vec![]) };
        let Some(data) = self.gameplay.as_ref() else { return (fastest, vec![]) };
        let lines = self.scenery_groups.active_barriers(t.track_barriers());
        let (main, mut choices) = super::super::shortcuts::plan(t, fastest.clone(), &data.shortcuts, &lines);
        let net = t.road_graph().0;
        let open = SegmentFilter { open: true, ..Default::default() };
        // Markers belong to many events. Closing all of them at once can
        // send a short leg around an entire district. Walk the search back
        // to the last legal alternative of comparable length on each leg.
        let usable = |i: usize, length: f32, steps: &[blackbox_roads::RouteStep]| {
            let original = fastest.legs[i].length;
            length <= original + (original * 0.25).min(250.)
                && steps.iter().all(|s| !blocked(order, s.segment, s.node_ind) && open.allows(net.segment(s.segment)))
        };
        choices.retain(|branch| usable(branch.legs[0], branch.line.length, &branch.line.steps));
        let mut restore = Vec::new();
        for (i, leg) in main.legs.iter().enumerate() {
            if usable(i, leg.length, &main.steps[leg.steps.clone()]) {
                continue;
            }
            if let Some(branch) = choices.iter_mut().rev().find(|branch| branch.legs.contains(&i)) {
                restore.push((i, branch.path.clone()));
                branch.legs.retain(|&leg| leg != i);
            } else if let Some(path) = fastest.leg_path(i) {
                restore.push((i, path));
            }
        }
        if restore.is_empty() {
            return (main, choices);
        }
        choices.retain(|branch| !branch.legs.is_empty());
        (Arc::new(t.splice_route(&main, &restore)), choices)
    }

    pub(super) fn road_leg(&mut self, order: &RoadOrder, rating: f32) -> Option<Leg> {
        let start = pose(self)?;
        let (gates, route) = self.road_course(order, start)?;
        let fastest = Arc::new(route);
        let (route, choices) = self.main_road(fastest.clone(), order);
        let t = self.traffic.as_mut()?;
        let (_, rival, _) = t.racers().find(|r| r.0 == SLOT)?;
        // The driver can still take the original fast line.
        t.set_racer_route(SLOT, fastest);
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
            rolling_dt: 0.,
            trace: None,
            finish: [None; 2],
            base_boost: order.base_boost,
            choices,
            detour: Default::default(),
            recovery: recovery::Watch::new(order.recovery_delay),
        })
    }
}

fn blocked(order: &RoadOrder, segment: u16, toward: usize) -> bool {
    order.blocked.iter().any(|&[id, mask]| id == segment && mask & (1 << toward) != 0)
}

#[test]
fn road_run_closures_only_exclude_the_requested_directions() {
    let mut order = RoadOrder::new(order::START);
    assert!(!blocked(&order, 0, 0));
    order.blocked = [[12, 1], [34, 3], [56, 2]];
    assert!(blocked(&order, 12, 0));
    assert!(!blocked(&order, 12, 1));
    assert!(blocked(&order, 34, 0) && blocked(&order, 34, 1));
    assert!(!blocked(&order, 56, 0));
    assert!(blocked(&order, 56, 1));
}

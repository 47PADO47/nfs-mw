//! Road guidance. The GPS owns the path. Only the visible part needs
//! contact queries, and the surface pass already depth-tests against traffic.

mod lane;

use blackbox_collision::CollisionWorld;
use blackbox_gfx::EffectVertex;
use blackbox_roads::{Gps, GpsState, RoadNetwork};
use glam::Vec3;

use super::super::{ai, drive, space};
use super::Guide;

const ICE: [u8; 3] = [88, 206, 255];
const RANGE: f32 = 155.0;
const STEP: f32 = 1.6;
const PERIOD: f32 = 24.0;

#[derive(Default)]
pub(super) struct Trail {
    enabled: bool,
    phase: f32,
    opacity: f32,
    searching: f32,
    path: Vec<u16>,
    segments: Vec<std::ops::Range<usize>>,
    points: Vec<Sample>,
}

#[derive(Clone, Copy)]
struct Sample {
    at: Vec3,
    distance: f32,
}

impl Guide {
    pub(in crate::scenes::world) fn draw_trail(
        &mut self,
        car: Vec3,
        traffic: &ai::TrafficWorld,
        collision: &CollisionWorld,
        sun: Vec3,
        out: &mut Vec<EffectVertex>,
    ) {
        if let Some(course) = &self.course {
            if self.trail.active() && self.trail.opacity > 0. {
                self.trail.prepare_course(traffic.road_graph().0, &course.route);
                let start = self.trail.points.partition_point(|p| p.distance < course.distance);
                self.trail.draw_from(start..self.trail.points.len(), course.distance, collision, sun, out);
            }
            return;
        }
        let Some(route) = self.route.as_ref() else { return };
        if !self.trail.active() || route.path().is_empty() || self.trail.opacity <= 0.0 {
            return;
        }
        let (net, _) = traffic.road_graph();
        self.trail.prepare(net, route);
        self.trail.draw(route, car, collision, sun, out);
    }
}

impl Trail {
    pub(super) fn set_enabled(&mut self, enabled: bool) {
        if enabled != self.enabled {
            self.enabled = enabled;
            self.reset();
        }
    }

    fn active(&self) -> bool {
        self.enabled
    }

    pub(super) fn reset(&mut self) {
        self.path.clear();
        self.points.clear();
        self.segments.clear();
        self.opacity = 0.0;
        self.searching = 0.0;
    }

    /// Keep a brief lane change from triggering a search. On a real wrong turn
    /// the old cue is already transparent before switching to the new route.
    pub(super) fn advance(&mut self, dt: f32, state: GpsState) -> bool {
        if !self.active() {
            return false;
        }
        self.phase = (self.phase + 6.0 * dt).rem_euclid(PERIOD);
        self.searching = match state {
            GpsState::Tracking => 0.0,
            GpsState::Searching => self.searching + dt,
        };
        let direction = match self.searching > 0.4 {
            true => -1.0,
            false => 1.0,
        };
        self.opacity = (self.opacity + direction * dt * 2.5).clamp(0.0, 1.0);
        if self.searching < 1.1 {
            return false;
        }
        self.searching = 0.4;
        true
    }

    /// A route retires its first segments as the car passes them. Keep the
    /// original arc lengths so the light and turn marks never restart there.
    fn prepare(&mut self, net: &RoadNetwork, route: &Gps) {
        let ids = route.path();
        if self.path.ends_with(ids) {
            return;
        }
        self.reset_path(ids);
        let mut distance = 0.0;
        for (i, section) in lane::path(net, route).into_iter().enumerate() {
            let Some(line) = section else {
                self.segments.push(0..0);
                continue;
            };
            let joined = self.segments.last().is_some_and(|range| !range.is_empty());
            let start = self.points.len() - usize::from(joined);
            let length = line.length(12);
            let end = match i + 1 == ids.len() {
                true => line.closest_t(route.target(), length),
                false => 1.0,
            };
            let steps = ((length * end / STEP).ceil() as usize).clamp(1, 1024);
            for j in usize::from(joined)..=steps {
                let at = space::to_render(line.position(end * j as f32 / steps as f32).to_array());
                if (joined || j > 0)
                    && let Some(prev) = self.points.last()
                {
                    let gap = at.distance(prev.at);
                    if gap < 0.04 {
                        continue;
                    }
                    distance += gap;
                }
                self.points.push(Sample { at, distance });
            }
            self.segments.push(start..self.points.len());
        }
    }

    /// Keep the same distance scale as timing, even on an offset lane through a bend.
    fn prepare_course(&mut self, net: &RoadNetwork, route: &blackbox_roads::Route) {
        if !self.points.is_empty() {
            return;
        }
        for (step, line) in route.steps.iter().zip(lane::course(net, route)) {
            let length = step.length(net);
            let count = (length / STEP).ceil().max(1.) as usize;
            for j in usize::from(!self.points.is_empty())..=count {
                let fraction = j as f32 / count as f32;
                let t = step.from_t + (step.to_t - step.from_t) * fraction;
                let at = space::to_render(line.position(t).to_array());
                self.points.push(Sample { at, distance: step.start + length * fraction });
            }
        }
    }

    fn reset_path(&mut self, path: &[u16]) {
        self.path.clear();
        self.path.extend_from_slice(path);
        self.segments.clear();
        self.points.clear();
    }

    fn draw(&mut self, route: &Gps, car: Vec3, collision: &CollisionWorld, sun: Vec3, out: &mut Vec<EffectVertex>) {
        let i = self.path.len() - route.path().len();
        let current = self.segments[i].clone();
        let Some((near, here)) = nearest(&self.points[current.clone()], car) else {
            // Restart the fade when the route reaches a lane we can show again.
            self.opacity = 0.0;
            return;
        };
        // A missing driving lane breaks the cue, even across a very short segment.
        let end = self.segments[i..].iter().take_while(|r| !r.is_empty()).last().map_or(current.end, |r| r.end);
        self.draw_from(current.start + near..end, here, collision, sun, out);
    }

    fn draw_from(
        &self,
        range: std::ops::Range<usize>,
        here: f32,
        collision: &CollisionWorld,
        sun: Vec3,
        out: &mut Vec<EffectVertex>,
    ) {
        if range.is_empty() {
            return;
        }
        let end = range.end;
        let stop = self.points[end - 1].distance;
        let mut last: Option<Section> = None;
        let mut daylight = 0.0;
        for k in range {
            let p = self.points[k];
            let ahead = p.distance - here;
            if ahead > RANGE || k + 1 == end {
                break;
            }
            if ahead < 1.0 {
                continue;
            }
            let tangent = self.points[k + 1].at - self.points[k.saturating_sub(1)].at;
            let turn = turn_strength(&self.points[..end], k);
            let fade = self.opacity * visibility(ahead, stop - p.distance);
            let wave = ((p.distance - self.phase) * std::f32::consts::TAU / PERIOD).cos();
            let section = contact(collision, p.at, tangent).map(|(centre, side)| {
                // Sample along fixed route intervals, not every vertex of the strip.
                if last.is_none() || k % 5 == 0 {
                    daylight = direct_sun(collision, centre, sun);
                }
                let strength = fade * intensity(turn, wave, daylight);
                Section { centre, side, strength, width: 0.175 + 0.0015 * ahead }
            });
            if let (Some(a), Some(b)) = (last, section)
                && connected(a.centre, b.centre)
            {
                ribbon(out, a, b, ICE);
                if k % 5 == 0 && turn > 0.05 {
                    chevron(out, a, b, ICE, turn * fade);
                }
            }
            last = section;
        }
    }
}

fn nearest(points: &[Sample], car: Vec3) -> Option<(usize, f32)> {
    points
        .windows(2)
        .enumerate()
        .map(|(i, pair)| {
            let delta = pair[1].at - pair[0].at;
            let t = (delta.dot(car - pair[0].at) / delta.length_squared().max(0.0001)).clamp(0.0, 1.0);
            let gap = (pair[0].at + delta * t).distance_squared(car);
            (i, pair[0].distance + t * delta.length(), gap)
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(i, d, _)| (i, d))
}

fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let v = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

fn visibility(ahead: f32, remaining: f32) -> f32 {
    smooth(3.0, 14.0, ahead) * (1.0 - smooth(87.0, RANGE, ahead)) * smooth(1.0, 16.0, remaining)
}

fn intensity(turn: f32, wave: f32, daylight: f32) -> f32 {
    0.42 + 0.38 * turn + 0.14 * wave + 0.18 * daylight * (1.0 - turn)
}

/// The sun vector is attenuated by overcast and night before the visibility query.
/// The local shadow check keeps the day boost out of tunnels and under bridges.
fn direct_sun(collision: &CollisionWorld, at: Vec3, sun: Vec3) -> f32 {
    let light = smooth(0.25, 0.7, sun.z);
    if light == 0.0 {
        return 0.0;
    }
    let from = at + Vec3::Z * 0.25;
    let to = from + sun.normalize() * 48.0;
    let options = blackbox_collision::RayOptions { skip_groups: true, ..Default::default() };
    match collision.ray_cast(space::to_physics(from), space::to_physics(to), &options) {
        Some(_) => 0.0,
        None => light,
    }
}

fn turn_strength(points: &[Sample], k: usize) -> f32 {
    let at = points[k].at;
    let before = (at - points[k.saturating_sub(6)].at).truncate().normalize_or_zero();
    let after = (points[(k + 16).min(points.len() - 1)].at - at).truncate().normalize_or_zero();
    smooth(0.015, 0.14, 1.0 - before.dot(after))
}

fn contact(collision: &CollisionWorld, at: Vec3, tangent: Vec3) -> Option<(Vec3, Vec3)> {
    // Limit both ends of the ray. A missing bridge must leave a gap rather
    // than painting the road underneath it.
    let [x, y, z] = space::to_physics(at);
    let hit = drive::drivable_ground_below(collision, x, z, y + 1.65, y - 1.65)?;
    let normal = space::to_render(hit.normal);
    if normal.z < 0.65 {
        return None;
    }
    let side = normal.cross(tangent).try_normalize()?;
    Some((space::to_render(hit.point) + normal * 0.055, side))
}

fn connected(a: Vec3, b: Vec3) -> bool {
    let v = b - a;
    v.length_squared() < 25.0 && v.z.abs() < 0.22 + 0.33 * v.truncate().length()
}

#[derive(Clone, Copy)]
struct Section {
    centre: Vec3,
    side: Vec3,
    strength: f32,
    width: f32,
}

impl Section {
    fn vertex(self, offset: f32, alpha: f32, [r, g, b]: [u8; 3]) -> EffectVertex {
        let position = (self.centre + self.side * (self.width * offset)).to_array();
        let color = [r, g, b, (255.0 * self.strength * alpha) as u8];
        // Constant centre UV avoids repeating the surface pass's tyre texture.
        EffectVertex { position, color, uv: [0.44, 0.5], detail: [0.0; 2] }
    }
}

fn ribbon(out: &mut Vec<EffectVertex>, a: Section, b: Section, rgb: [u8; 3]) {
    // A soft edge around a narrow core. Shared end sections keep the strips
    // continuous over changes of grade and through tight bends.
    for sign in [-1.0, 1.0] {
        let mut left = [a.vertex(0.0, 1.0, rgb), b.vertex(0.0, 1.0, rgb)];
        for (offset, opacity) in [(0.56, 0.72), (1.0, 0.24), (2.6, 0.0)] {
            let right = [a.vertex(sign * offset, opacity, rgb), b.vertex(sign * offset, opacity, rgb)];
            out.extend_from_slice(&[left[0], right[0], right[1], left[0], right[1], left[1]]);
            left = right;
        }
    }
}

fn chevron(out: &mut Vec<EffectVertex>, a: Section, b: Section, rgb: [u8; 3], strength: f32) {
    for sign in [-1.0, 1.0] {
        let arm = a.centre + a.side * (0.98 * sign);
        let tip = b.centre;
        let side = (arm - tip).cross(Vec3::Z).normalize_or_zero();
        let tail = Section { centre: arm, side, width: 0.135, strength: strength * 0.64 };
        let head = Section { centre: tip, side, width: 0.165, strength };
        ribbon(out, tail, head, rgb);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn road_run_trail_keeps_its_lane_and_distance_across_two_gates() {
        use blackbox_roads::{RoadNode, RoadProfile, RoadSegment, Route, RouteStep, Zone, zone};
        let node = |z| RoadNode { position: Vec3::Z * z, profile: 0, segments: vec![0] };
        let net = RoadNetwork {
            nodes: vec![node(0.), node(120.)],
            segments: vec![RoadSegment {
                nodes: [0, 1],
                length: 120.,
                road: None,
                flags: 0,
                start_handle: Vec3::ZERO,
                end_handle: Vec3::ZERO,
                packed_xz: None,
            }],
            profiles: vec![RoadProfile { middle: 0, zones: vec![Zone { kind: zone::TRAFFIC, width: 4., offset: 3. }] }],
            roads: vec![],
        };
        let steps = (0..3)
            .map(|leg| RouteStep {
                segment: 0,
                node_ind: 1,
                from_t: leg as f32 / 3.,
                to_t: (leg + 1) as f32 / 3.,
                start: 40. * leg as f32,
                leg,
            })
            .collect();
        let route = Route { steps, legs: vec![], length: 120. };
        let mut trail = Trail::default();
        trail.prepare_course(&net, &route);
        assert!(trail.points.windows(2).all(|p| p[0].distance < p[1].distance && p[0].at.distance(p[1].at) < 1.7));
        for d in [40., 80.] {
            assert_eq!(trail.points.iter().filter(|p| (p.distance - d).abs() < 0.01).count(), 1);
        }
        assert!(trail.points.iter().all(|p| (p.at.y.abs() - 3.).abs() < 0.01));
        assert!((trail.points.last().unwrap().distance - route.length).abs() < 0.01);
    }

    #[test]
    fn the_line_eases_out_before_a_missing_lane() {
        assert_eq!(visibility(25.0, 20.0), 1.0);
        assert!(visibility(25.0, 10.0) < 1.0);
        assert!(visibility(25.0, 10.0) > visibility(25.0, 4.0));
        assert_eq!(visibility(25.0, 0.5), 0.0);
        assert_eq!(visibility(1.0, 50.0), 0.0);
        assert_eq!(visibility(RANGE, 50.0), 0.0);
    }

    #[test]
    fn only_a_sunlit_straight_needs_the_extra_contrast() {
        assert_eq!(intensity(0.0, 0.0, 0.0), 0.42);
        assert!(intensity(0.0, 0.0, 1.0) > intensity(0.0, 0.0, 0.0));
        assert_eq!(intensity(1.0, 1.0, 1.0), intensity(1.0, 1.0, 0.0));
    }

    #[test]
    fn short_lane_changes_keep_the_route_and_rerouting_waits_for_the_fade() {
        let mut trail = Trail { enabled: true, opacity: 1.0, ..Default::default() };
        assert!(!trail.advance(0.3, GpsState::Searching));
        assert_eq!(trail.opacity, 1.0);
        assert!(!trail.advance(0.1, GpsState::Tracking));
        assert!(!trail.advance(0.7, GpsState::Searching));
        assert!(trail.advance(0.5, GpsState::Searching));
        assert_eq!(trail.opacity, 0.0);
        assert!(!Trail::default().advance(2.0, GpsState::Searching));
    }

    #[test]
    fn the_nearest_arc_length_distinguishes_stacked_roads() {
        let at = |x, z, distance| Sample { at: Vec3::new(x, 0.0, z), distance };
        let points = [at(0.0, 7.0, 0.0), at(10.0, 7.0, 10.0), at(10.0, 0.0, 17.0), at(0.0, 0.0, 27.0)];
        assert_eq!(nearest(&points, Vec3::new(4.0, 0.0, 0.0)), Some((2, 23.0)));
        assert_eq!(nearest(&points, Vec3::new(4.0, 0.0, 7.0)), Some((0, 4.0)));
        assert!(!connected(points[1].at, points[2].at));
        assert!(connected(Vec3::ZERO, Vec3::new(2.0, 0.0, 0.45)));
    }

    #[test]
    fn turn_marks_lead_a_corner_but_not_a_straight() {
        let path: Vec<_> = (0..60)
            .map(|i| Sample { at: Vec3::new(i.min(25) as f32, (i - 25).max(0) as f32, 0.0), distance: i as f32 })
            .collect();
        assert_eq!(turn_strength(&path, 8), 0.0);
        assert!(turn_strength(&path, 20) > 0.9);
        assert_eq!(turn_strength(&path, 45), 0.0);
    }
}

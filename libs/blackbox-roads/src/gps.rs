//! The GPS route: a path from the car to a chosen point, and the point a look-ahead distance along it that the
//! arrow aims at. Engine-generic: the caller gives the car's position, heading and velocity, and the target.
//! Spec: `docs/specs/ai-pathfinder.md` (Ã‚Â§7). The original's constants are below, all **[decomp]**.

use glam::Vec3;

use crate::{
    Bezier, LaneType, NavKind, PathState, PathType, RoadNav, RoadNetwork, SegmentFilter, SegmentIndex, SplitMix,
    centre_line,
};

/// The look-ahead distance is the car's speed along the route times `LOOK_AHEAD_SECONDS`, kept between the two bounds (metres).
pub const LOOK_AHEAD_MIN: f32 = 20.0;
pub const LOOK_AHEAD_MAX: f32 = 80.0;
pub const LOOK_AHEAD_SECONDS: f32 = 3.0;
/// How fast the look-ahead moves towards its wanted value, metres per second.
pub const LOOK_AHEAD_CATCH_UP: f32 = 10.0;
/// The largest distance the car may be from the route before the GPS is lost (metres). Asking for a smaller
/// value (below 0.1 m) uses this default.
pub const MAX_DEVIATION: f32 = 200.0;
/// The car within this distance of the target finishes the route (metres).
pub const ARRIVAL_DISTANCE: f32 = 30.0;

/// Whether the car is on the route. A GPS that is searching has lost its lane but still points at the route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpsState {
    Tracking,
    Searching,
}

/// Why the route ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpsEnd {
    Finished,
    Lost,
}

/// A place on the route: the point and the route's unit direction there.
#[derive(Debug, Clone, Copy)]
struct Aim {
    position: Vec3,
    direction: Vec3,
}

/// A route being followed. Create one with [`Gps::engage`], then call [`Gps::update`] every frame.
#[derive(Debug, Clone)]
pub struct Gps {
    /// The navigator on the car, holding the route from the car's segment to the target.
    nav: RoadNav,
    /// The point the arrow aims at: a look-ahead distance along the route from the car.
    aim: Aim,
    target: Vec3,
    max_deviation: f32,
    look_ahead: f32,
    deviation: f32,
    state: GpsState,
    rng: SplitMix,
}

impl Gps {
    /// Starts a route from the car to `target`. `max_deviation` of 0.1 m or less uses [`MAX_DEVIATION`].
    /// Returns `None` if the car is not on the road or there is no route; nothing changes then.
    pub fn engage(
        net: &RoadNetwork,
        index: &SegmentIndex,
        car: Vec3,
        heading: Vec3,
        target: Vec3,
        max_deviation: f32,
    ) -> Option<Self> {
        let filter = SegmentFilter::default();
        let mut nav = RoadNav::new(NavKind::Path, LaneType::Racing, filter);
        if !place_car(&mut nav, net, index, car, heading) {
            return None;
        }
        if nav.find_path_to(net, index, target, None, PathType::Gps) != PathState::Full {
            return None;
        }
        // The first aim point is a look-ahead distance along the route, not the car's own place on it.
        let mut rng = SplitMix(0);
        let aim = aim_ahead(&nav, net, LOOK_AHEAD_MIN, &mut rng);
        Some(Self {
            nav,
            aim,
            target,
            max_deviation: if max_deviation < 0.1 { MAX_DEVIATION } else { max_deviation },
            look_ahead: LOOK_AHEAD_MIN,
            deviation: 0.0,
            state: GpsState::Tracking,
            rng,
        })
    }

    /// One frame: re-places the car on the route, moves the look-ahead point and reports the end of the route.
    /// `velocity` is the car's velocity in metres per second; `dt` the frame time in seconds.
    pub fn update(
        &mut self,
        net: &RoadNetwork,
        index: &SegmentIndex,
        car: Vec3,
        heading: Vec3,
        velocity: Vec3,
        dt: f32,
    ) -> Option<GpsEnd> {
        if car.distance(self.target) <= ARRIVAL_DISTANCE {
            return Some(GpsEnd::Finished);
        }
        let placed = place_car(&mut self.nav, net, index, car, heading);
        if placed && self.nav.on_path(net) {
            self.state = GpsState::Tracking;
            self.drop_passed();
        } else {
            self.state = GpsState::Searching;
            let Some((segment, t, direction)) = closest_on_path(net, &self.nav.path, car) else {
                return Some(GpsEnd::Lost);
            };
            self.nav.init_at_segment(net, segment, t, car, direction, true);
            self.nav.set_lateral_offset(net, 0.0);
        }
        let along = velocity.dot(self.nav.forward.normalize_or_zero());
        let wanted = (along * LOOK_AHEAD_SECONDS).clamp(LOOK_AHEAD_MIN, LOOK_AHEAD_MAX);
        let step = LOOK_AHEAD_CATCH_UP * dt;
        self.look_ahead += (wanted - self.look_ahead).clamp(-step, step);
        self.aim = aim_ahead(&self.nav, net, self.look_ahead, &mut self.rng);
        // The deviation is measured to the point aimed at, and only while searching.
        self.deviation = match self.state {
            GpsState::Tracking => 0.0,
            GpsState::Searching => car.distance(self.aim.position) / self.max_deviation,
        };
        (self.deviation > 1.0).then_some(GpsEnd::Lost)
    }

    /// Drops the segments of the route the car has left behind: the route then starts at the car's segment.
    fn drop_passed(&mut self) {
        let Some(at) = self.nav.path.iter().position(|&segment| segment == self.nav.segment) else { return };
        self.nav.path.drain(..at);
    }

    /// The point the arrow aims at: a look-ahead distance along the route from the car.
    pub fn arrow_point(&self) -> Vec3 {
        self.aim.position
    }

    /// The route's unit direction at the arrow point.
    pub fn arrow_heading(&self) -> Vec3 {
        self.aim.direction
    }

    /// How far a searching car is from the arrow point, as a share of the largest deviation; 0 while tracking.
    pub fn deviation(&self) -> f32 {
        self.deviation
    }

    /// Unit direction from the car towards the arrow point, or `None` when it is on top of the car.
    pub fn arrow_direction(&self, car: Vec3) -> Option<Vec3> {
        (self.arrow_point() - car).try_normalize()
    }

    pub fn state(&self) -> GpsState {
        self.state
    }

    pub fn target(&self) -> Vec3 {
        self.target
    }

    pub fn look_ahead(&self) -> f32 {
        self.look_ahead
    }

    /// The route's segments, start first (for drawing it on the map).
    pub fn path(&self) -> &[u16] {
        &self.nav.path
    }
}

/// Where a navigator on the route ends up `distance` metres on from `nav`. A copy walks it: a path navigator retires the
/// route's segments it walks past, and the route must keep the segments between the car and the aim point.
fn aim_ahead(nav: &RoadNav, net: &RoadNetwork, distance: f32, rng: &mut SplitMix) -> Aim {
    let mut ahead = nav.clone();
    ahead.advance(net, distance, Vec3::ZERO, rng);
    Aim { position: ahead.position, direction: ahead.forward.normalize_or_zero() }
}

fn place_car(nav: &mut RoadNav, net: &RoadNetwork, index: &SegmentIndex, car: Vec3, heading: Vec3) -> bool {
    let allows = |s| nav.filter.allows(net.segment(s));
    let Some(hit) = crate::locate::locate_with(net, index, car, heading, 1.0, allows, car_projection) else {
        return false;
    };
    nav.init_at_segment(net, hit.segment, hit.t, car, heading, true);
    nav.set_lateral_offset(net, 0.0);
    true
}

fn chord_projection(line: &Bezier, point: Vec3) -> f32 {
    let chord = line.end() - line.start();
    ((point - line.start()).dot(chord) / chord.length_squared().max(crate::MIN_CHORD.powi(2))).clamp(0.0, 1.0)
}

/// Each pass probes only the side suggested by the chord. Trying both sides can select a
/// different road where two curves meet, changing the entire route out of a parking area.
fn car_projection(line: &Bezier, point: Vec3, length: f32) -> f32 {
    let mut t = chord_projection(line, point);
    let chord = line.end() - line.start();
    let mut delta = point - line.position(t);
    for metres in [1.0, 0.25] {
        let step = metres / length.max(1.0);
        let step = if delta.dot(chord) < 0.0 { -step } else { step };
        loop {
            let next = t + step;
            if next <= 0.0 || next >= 1.0 || next == t {
                break;
            }
            let candidate = point - line.position(next);
            if candidate.length_squared() > delta.length_squared() {
                break;
            }
            t = next;
            delta = candidate;
        }
    }
    t
}

/// Searching uses the nearest chord and the route's direction, even when the car faces away.
fn closest_on_path(net: &RoadNetwork, path: &[u16], point: Vec3) -> Option<(u16, f32, Vec3)> {
    let mut best = None;
    let mut nearest = f32::INFINITY;
    for (i, &segment) in path.iter().enumerate() {
        let line = centre_line(net, segment, 1);
        let t = chord_projection(&line, point);
        let distance = line.start().lerp(line.end(), t).distance_squared(point);
        if distance < nearest {
            nearest = distance;
            best = Some((i, t, line.tangent(t)));
        }
    }
    let (i, t, tangent) = best?;
    let [start, end] = net.segment(path[i]).nodes;
    let reverse = path.get(i + 1).is_some_and(|&s| net.segment(s).nodes.contains(&start))
        || (i > 0 && net.segment(path[i - 1]).nodes.contains(&end));
    Some((path[i], t, if reverse { -tangent } else { tangent }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gps_does_not_backtrack_around_a_bend_past_the_end_of_its_chord() {
        let line = Bezier::with_handles(Vec3::ZERO, Vec3::Z * 10.0, Vec3::X * 10.0, Vec3::Z * 30.0);
        let car = Vec3::new(5.0, 0.0, 31.0);
        // An inward probe would improve the curve distance, but the car is beyond the chord.
        assert!(line.closest_t(car, 35.0) < 0.99);
        assert_eq!(car_projection(&line, car, 35.0), 1.0);
    }
}

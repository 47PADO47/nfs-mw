//! What a traffic car decides every think: how far ahead to keep its cursor and how fast to go.
//! Spec: `docs/specs/ai-traffic.md` (§3).

use blackbox_driver::ramp;
use blackbox_roads::{Body, Neighbour, Occlusion, RandomSource, RoadNav, RoadNetwork, trail_curvature, zone};
use glam::Vec3;

/// Ten ticks on the shared physics clock (6 Hz at 60 Hz). The original variable task's rate 0.1
/// counts rendered frames, not seconds; this adapter keeps decisions independent of render rate.
pub const THINK_STEPS: u32 = 10;
/// Seconds between thinks.
pub const THINK_PERIOD: f32 = THINK_STEPS as f32 * crate::scenes::world::drive::STEP;

/// Posted speeds in metres per second: 35 mph on streets, 55 mph where there are four or more traffic
/// lanes.
pub const STREET_SPEED: f32 = 35.0 * MPH;
pub const HIGHWAY_SPEED: f32 = 55.0 * MPH;
/// Metres per second in one mile per hour.
pub const MPH: f32 = 0.447_04;
/// Traffic lane zones (both directions) that make a road a highway.
const HIGHWAY_LANES: usize = 4;
/// Lateral acceleration (in g) traffic and cops take bends at.
const TRAFFIC_LATERAL_G: f32 = 0.6;
const COP_LATERAL_G: f32 = 1.6;
const GRAVITY: f32 = 9.8;
/// The speed a car that was parked may always ask for, so that it pulls away. Elsewhere the original's rule stands: a car
/// that has come to a halt stays on the brake until the manager removes it
/// (`docs/specs/traffic-race-driving.md`).
const CREEP_SPEED: f32 = 1.0;
/// A traffic car never asks for more than this much above its current speed per second.
const ACCELERATION_CAP: f32 = 2.0;
/// Search radius before the first traffic decision.
pub(super) const INITIAL_AVOIDABLE_RADIUS: f32 = 20.0;

/// The distance ahead of the car the cursor is kept at: 10 m when slow, 30 m when fast, plus a think
/// of travel and the car's radius.
pub fn look_ahead(speed: f32, think: f32, radius: f32) -> f32 {
    let base = 10.0 + 20.0 * ramp(speed, 0.0, 25.0);
    base + speed * think + radius
}

/// The radius stored by a decision, before the physical-step speed extension.
fn decision_radius(speed: f32, dt: f32, radius: f32, blocked: bool) -> f32 {
    match blocked {
        true => 30.0 + speed * dt + radius,
        false => look_ahead(speed, dt, radius),
    }
}

/// Whether the sweep of `other` meets a traffic car's: squares around both cars whose half sizes are their sweeps, a sweep
/// being the larger of the advertised radius and twice the speed. `mine` is the traffic car's own sweep. So a fast racer is
/// seen long before it comes within the traffic car's own reach (`docs/specs/traffic-race-driving.md`).
fn sweeps_meet(body: &Body, mine: f32, other: &Neighbour) -> bool {
    let delta = other.body.position - body.position;
    let reach = mine + other.radius.max(2.0 * other.body.velocity.length());
    delta.x.abs() <= reach && delta.z.abs() <= reach
}

/// Refresh steering along an existing trail without advancing its cursor or choosing another road. `sweep` is the car's own.
pub(super) fn steering_occlusion(
    nav: &mut RoadNav,
    body: &Body,
    sweep: f32,
    others: impl IntoIterator<Item: Into<Neighbour>>,
) -> Option<Occlusion> {
    let near = others.into_iter().map(Into::into).filter(|other| sweeps_meet(body, sweep, other));
    nav.update_traffic_occlusion(body, near)
}

/// How a car cruises: its speed on streets and on roads with four or more traffic lanes, and how hard it
/// takes bends. Traffic gets the numbers of the pattern it spawned in, patrol cops the search-mode speeds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cruise {
    pub street: f32,
    pub highway: f32,
    pub lateral_g: f32,
    /// A cop may accelerate as hard as it likes; traffic never asks for much more than it has.
    pub limit_acceleration: bool,
    /// Pulls away from a standstill. Traffic of the original stays where it stopped.
    pub sets_off: bool,
    /// Scripted cars use a fixed speed and the direction of their target marker at junctions.
    pub scripted_target: Option<Vec3>,
}

impl Cruise {
    pub fn traffic(street: f32, highway: f32) -> Self {
        Self {
            street,
            highway,
            lateral_g: TRAFFIC_LATERAL_G,
            limit_acceleration: true,
            sets_off: false,
            scripted_target: None,
        }
    }

    pub fn patrol(street: f32, highway: f32) -> Self {
        Self {
            street,
            highway,
            lateral_g: COP_LATERAL_G,
            limit_acceleration: false,
            sets_off: false,
            scripted_target: None,
        }
    }
}

impl Default for Cruise {
    fn default() -> Self {
        Self::traffic(STREET_SPEED, HIGHWAY_SPEED)
    }
}

/// The speed limit posted on the segment the cursor is on: the highway speed when either end of the segment has
/// that many traffic lanes, both directions counted.
pub fn posted_speed(net: &RoadNetwork, nav: &RoadNav, cruise: &Cruise) -> f32 {
    let traffic_lanes = |node: u16| {
        let profile = net.profile_at(nav.segment, node);
        profile.zones.iter().filter(|z| z.kind == zone::TRAFFIC).count()
    };
    let lanes = net.segment(nav.segment).nodes.into_iter().map(traffic_lanes).max().unwrap_or(0);
    match lanes >= HIGHWAY_LANES {
        true => cruise.highway,
        false => cruise.street,
    }
}

/// Signed distance of the cursor ahead of the car along the cursor's forward vector.
pub fn cursor_ahead(nav: &RoadNav, car: Vec3) -> f32 {
    nav.forward.dot(nav.position - car)
}

/// What a traffic car knows of itself when it thinks.
#[derive(Debug, Clone, Copy)]
pub struct CarState {
    pub body: Body,
    /// Signed speed along the car, m/s.
    pub forward_speed: f32,
    /// Bounding radius, metres.
    pub radius: f32,
    /// Physical body mass; the following-distance calculation separately accounts for tractors.
    pub mass: f32,
    pub tractor: bool,
}

/// The result of a think.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Think {
    /// The point to steer at (physics space).
    pub target: Vec3,
    pub speed: f32,
    /// Another car blocks the view along the trail.
    pub blocked: bool,
    /// Obstacle-search radius retained until the next decision.
    pub avoidable_radius: f32,
    /// The speed the road alone allows: the posted one, less in a bend, nothing at a dead end.
    pub free: f32,
}

/// The stopping distance behind a car ahead: 3 m when slow up to 50 m at the top of the table.
pub(super) fn stopping_distance(speed: f32, mass: f32) -> f32 {
    3.0 + 47.0 * (speed * (mass * 0.0005).max(1.0) / 80.0).clamp(0.0, 1.0)
}

/// The effective mass used only when slowing for a vehicle ahead, not by the rigid body.
fn following_mass(car: &CarState) -> f32 {
    match car.tractor {
        true => car.mass * 2.0,
        false => car.mass,
    }
}

/// The other cars as a think reads them: every body of the step's snapshot (`simulation.rs`) except the thinking car
/// `me`, in snapshot order, then the player, with the avoidance radius each advertises (the player has the default).
/// Nothing is copied; the snapshot is read in place.
pub fn neighbours<'a>(
    bodies: &'a [(Body, bool)],
    radii: &'a [f32],
    me: usize,
    player: Option<Body>,
) -> impl Iterator<Item = Neighbour> + Clone + 'a {
    let radius = |i: usize| radii.get(i).copied().unwrap_or(blackbox_roads::DEFAULT_AVOID_RADIUS);
    bodies
        .iter()
        .enumerate()
        .filter(move |&(i, _)| i != me)
        .map(move |(i, b)| Neighbour { body: b.0, radius: radius(i) })
        .chain(player.map(Neighbour::from))
}

/// The traffic think: keep the cursor ahead of the car, find the steering point past other cars and pick
/// a speed. `was_blocked` is the result of the previous think (a blocked car looks further ahead). `others` are
/// the other cars as bodies (see [`neighbours`]).
#[cfg(test)]
pub fn think(
    net: &RoadNetwork,
    nav: &mut RoadNav,
    car: &CarState,
    others: impl IntoIterator<Item = Body>,
    was_blocked: bool,
    rng: &mut impl RandomSource,
    cruise: &Cruise,
) -> Think {
    think_with_delta(THINK_PERIOD, net, nav, car, others, was_blocked, rng, cruise)
}

#[allow(clippy::too_many_arguments)]
pub fn think_with_delta(
    dt: f32,
    net: &RoadNetwork,
    nav: &mut RoadNav,
    car: &CarState,
    others: impl IntoIterator<Item: Into<Neighbour>>,
    was_blocked: bool,
    rng: &mut impl RandomSource,
    cruise: &Cruise,
) -> Think {
    let speed = car.body.velocity.length();
    let look = decision_radius(speed, dt, car.radius, was_blocked);
    let ahead = cursor_ahead(nav, car.body.position);
    if !nav.dead_end && ahead < look {
        let toward =
            cruise.scripted_target.map_or(Vec3::ZERO, |target| (target - car.body.position).normalize_or_zero());
        nav.advance_with_lookahead(net, look - ahead, toward, look, rng);
    }
    let occlusion = steering_occlusion(nav, &car.body, look.max(2.0 * speed), others);
    let target = occlusion.as_ref().map_or(nav.position, |o| o.position);
    let blocked = occlusion.as_ref().is_some_and(|o| o.avoidable != 0);
    let (speed, free) = compute_speed(net, nav, car, occlusion.as_ref(), cruise, dt);
    Think { target, speed, free, blocked, avoidable_radius: look }
}

/// The wanted speed: the posted one, limited by the bends ahead and by the car in front, nothing at a dead end, and never far
/// above the current speed. With it comes the speed the road alone allows.
fn compute_speed(
    net: &RoadNetwork,
    nav: &RoadNav,
    car: &CarState,
    occlusion: Option<&Occlusion>,
    cruise: &Cruise,
    dt: f32,
) -> (f32, f32) {
    if nav.dead_end {
        return (0.0, 0.0);
    }
    let posted = posted_speed(net, nav, cruise);
    let current = car.body.velocity.length();
    let mut desired = posted;
    let mut free = posted;
    if cruise.scripted_target.is_none()
        && let (Some(o), Some(trail)) = (occlusion, nav.trail())
    {
        let k = trail_curvature(
            trail.cookies(),
            o.current_index,
            car.body.position,
            o,
            nav.position,
            o.speed_along_aim(&car.body),
        );
        let a = cruise.lateral_g * GRAVITY;
        desired = desired.min((a / (a / (posted * posted)).max(k.abs())).sqrt());
        free = desired;
        if o.avoidable != 0 && !o.from_behind {
            let length = 2.0 * car.radius;
            let distance = (o.apex.distance(car.body.position) - length).max(0.0);
            let stop = stopping_distance(current, following_mass(car));
            if distance < stop {
                desired = (o.trail_speed * distance / stop).clamp(0.0, desired).min(current);
            }
        }
    }
    if !cruise.limit_acceleration {
        return (desired, free);
    }
    let cap = current.max(0.0) + ACCELERATION_CAP * dt;
    // The pedals read anything under 0.5 m/s as "stop", so the cap keeps a stopped car where it is.
    let floor = match cruise.sets_off {
        true => CREEP_SPEED,
        false => 0.0,
    };
    (desired.min(cap.max(floor)), free)
}

#[cfg(test)]
mod tests;

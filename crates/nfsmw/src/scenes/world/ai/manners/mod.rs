//! How a traffic car behaves at the junctions: it stops for the lights, waits its turn, and signals. The original has none
//! of this; everything here is an extension that only runs with the `traffic_lights` or `turn_signals` setting on.
//!
//! The original driver keeps steering and choosing roads. [`Manners`] sits beside it. It asks the road cursor for the next
//! turn early (`RoadNav::turn_ahead`), and near a junction with working lights it takes over the speed: the light, the car
//! in front, whatever is still in the junction and a blocked exit each give an acceleration, and the lowest wins.
//! Spec: `docs/specs/traffic-signals.md`.

use blackbox_roads::{
    Body, Light, RoadNav, RoadNetwork, STOP_LINE_DISTANCE, SignalController, SplitMix, Turn, TurnSide,
};
use glam::Vec3;

use crate::scenes::world::StateHasher;

mod crossing;
mod follow;
mod indicator;
mod route;
mod signalling;
mod style;

pub(super) use indicator::Signal;

use follow::{Pace, STANDING, braking_needed};
use indicator::Indicator;
use route::{Route, flat};
use signalling::Signalling;
use style::Style;

/// How far ahead of the car a driver looks for the next junction, metres.
const REACH: f32 = 90.0;
/// A car whose front is this far (metres) past the line still counts as waiting at it.
const LINE_TOLERANCE: f32 = 1.5;
/// A red light that would take harder braking than this (m/s squared) is driven through: the car was put on the road
/// right in front of it.
const EMERGENCY: f32 = 7.0;
/// Cars further along the route than this (metres) are not looked at.
const LEADER_REACH: f32 = 70.0;
/// Behind a car nearer than this (metres) the driver stays in the lane instead of steering round it.
const QUEUE_REACH: f32 = 25.0;
/// Below this speed (m/s) with the lights on a car is governed here, so a queue of any length moves off again.
const SLOW: f32 = 3.0;
/// A car hands its speed back to the original driver at this speed (m/s).
const RELEASE: f32 = 6.0;
/// A left turn that let nobody pass at the line can still wait this far (metres) inside the junction, short of the lane it
/// crosses.
const INSIDE: f32 = 3.0;
/// Seconds a driver waits for something that stands across the way before easing past it, and once the light has changed and
/// the junction has to be cleared.
const PATIENCE: f32 = 6.0;
const HURRY: f32 = 1.0;
/// So long (seconds) after the light turned green a driver lets the cars of the other road leave the junction first.
const CLEARING: f32 = 6.0;
/// Metres between a turn's entry and a car that has lost it (it was pushed off the road, or put elsewhere).
const LOST: f32 = 130.0;

/// The junctions as the cars see them this step.
#[derive(Debug, Clone, Copy)]
pub struct Lights<'a> {
    pub controller: &'a SignalController,
    /// Seconds of simulated time since the clock started.
    pub time: f32,
    /// Whether each junction has a light that can be seen burning, by junction index.
    pub shown: &'a [bool],
    /// Cars stop for the lights now.
    pub obey: bool,
    /// Drivers may choose their exit early. Not in a race or a chase, where the traffic keeps to the original's choices.
    pub plan: bool,
    /// The side each car signals, by car index.
    pub sides: &'a [Option<TurnSide>],
    /// How many of the bodies of the step are vehicles; loose props come after them.
    pub vehicles: usize,
}

/// What a decision about the speed takes in.
pub(super) struct Scene<'a> {
    pub lights: Option<Lights<'a>>,
    pub body: Body,
    /// The bodies of the step, of which `me` is this car.
    pub bodies: &'a [(Body, bool)],
    pub me: usize,
    pub player: Option<Body>,
    /// The speed (m/s) the road allows with nothing in the way.
    pub free: f32,
    pub dt: f32,
}

impl Scene<'_> {
    /// Every other vehicle, with the side it signals.
    fn others(&self) -> impl Iterator<Item = (&Body, Option<TurnSide>)> + Clone {
        let (vehicles, sides) = self.lights.map_or((self.bodies.len(), &[][..]), |l| (l.vehicles, l.sides));
        let vehicles = self.bodies.iter().take(vehicles).enumerate().filter(|&(i, _)| i != self.me);
        let vehicles = vehicles.map(move |(i, (body, _))| (body, sides.get(i).copied().flatten()));
        vehicles.chain(self.player.iter().map(|body| (body, None)))
    }
}

/// The stop line ahead and its light.
#[derive(Debug, Clone, Copy)]
struct Line {
    /// Metres from the car's front.
    distance: f32,
    light: Light,
}

#[derive(Debug, Clone)]
pub(super) struct Manners {
    style: Style,
    /// The car's own draws for its exits: the shared stream stays as it is.
    exits: SplitMix,
    turn: Option<Turn>,
    /// The turn after a `turn` that goes straight on, for the driver to signal in time. It becomes the `turn` when that one
    /// is over.
    coming: Option<Turn>,
    /// The car's front is past the stop line of `turn`.
    crossed: bool,
    /// The connector of the last finished turn, while the cursor may still be on it.
    done: Option<u16>,
    route: Route,
    /// The speed control, while a junction governs the car.
    pace: Option<Pace>,
    /// Whether the driver stops for the light that is not green now.
    stops: Option<bool>,
    /// Seconds the light ahead has been green.
    green: f32,
    /// Seconds the car has stood with nothing but others in its way.
    stuck: f32,
    /// The car is held by a light that is not green.
    waiting: bool,
    /// Stay in the lane, behind the car in front.
    in_lane: bool,
    signalling: Signalling,
    indicator: Indicator,
}

impl Manners {
    /// The driver of the car with this entity id.
    pub fn new(entity: u32, heavy: bool) -> Self {
        Self {
            style: Style::new(entity, heavy),
            exits: SplitMix(u64::from(entity).wrapping_mul(0x9E37_79B9_7F4A_7C15)),
            turn: None,
            coming: None,
            crossed: false,
            done: None,
            route: Route::default(),
            pace: None,
            stops: None,
            green: 0.0,
            stuck: 0.0,
            waiting: false,
            in_lane: false,
            signalling: Signalling::default(),
            indicator: Indicator::default(),
        }
    }

    /// Forgets the junction: the car was given another road or another driver.
    pub fn reset(&mut self) {
        (self.turn, self.coming) = (None, None);
        self.crossed = false;
        self.signalling.clear();
        self.indicator.want(None);
        self.let_go();
    }

    /// Gives the speed back to the original driver.
    pub fn let_go(&mut self) {
        self.pace = None;
        self.stops = None;
        self.waiting = false;
        self.in_lane = false;
        self.stuck = 0.0;
    }

    /// What the next steps depend on. A car that never met the extension adds nothing, so the hash of a run without it stays
    /// what it was.
    pub fn hash_into(&self, hash: &mut StateHasher) {
        let [turn, coming] = [&self.turn, &self.coming].map(|turn| turn.as_ref().map(|turn| turn.connector));
        for connector in [turn, coming, self.done].into_iter().flatten() {
            hash.u32(u32::from(connector));
            hash.bool(self.crossed);
            hash.u32(self.exits.0 as u32);
        }
        if let Some(pace) = &self.pace {
            pace.hash_into(hash);
            hash.f32(self.green);
            hash.f32(self.stuck);
            hash.u32(self.stops.map_or(0, |stops| 1 + u32::from(stops)));
            hash.bool(self.in_lane);
        }
        self.indicator.hash_into(hash);
    }

    pub fn is_waiting(&self) -> bool {
        self.waiting
    }

    /// Whether the car's speed is governed here.
    pub fn governs(&self) -> bool {
        self.pace.is_some()
    }

    pub fn side(&self) -> Option<TurnSide> {
        self.indicator.side()
    }

    /// Keeps up with the turn the car is making and finds the next one, before the cursor moves on.
    pub fn look(&mut self, lights: &Lights<'_>, net: &RoadNetwork, nav: &mut RoadNav, body: &Body) {
        self.signalling.look(net, nav, body);
        if self.turn.as_ref().is_some_and(|turn| is_over(turn, body)) {
            // The cursor is through the junction behind it by now, so that one is not found a second time.
            self.done = self.turn.take().map(|turn| turn.connector);
            self.turn = self.coming.take();
            self.crossed = false;
            self.stops = None;
        }
        if self.coming.as_ref().is_some_and(|turn| is_over(turn, body)) {
            self.coming = None;
        }
        if let Some(turn) = &self.turn {
            // The next junction may be close behind one the car only drives through.
            if lights.plan && self.coming.is_none() && turn.side.is_none() && nav.segment != turn.segment {
                let next = nav.turn_ahead(net, REACH, &mut self.exits);
                self.coming = next.filter(|next| next.connector != turn.connector);
            }
            return;
        }
        let next = match lights.plan {
            true => nav.turn_ahead(net, REACH, &mut self.exits),
            false => None,
        };
        self.turn = next.or_else(|| nav.turn_taken(net).filter(|turn| self.done != Some(turn.connector)));
    }

    fn line(&mut self, scene: &Scene<'_>) -> Option<Line> {
        let lights = scene.lights.filter(|l| l.obey)?;
        let turn = self.turn.as_ref().filter(|_| !self.crossed)?;
        let index = lights.controller.approach_on(turn.node, turn.segment)?;
        let approach = &lights.controller.approaches()[index];
        if !lights.shown.get(approach.junction).copied().unwrap_or(false) {
            return None;
        }
        let body = &scene.body;
        let (to_line, heading) = (flat(approach.stop_position) - flat(body.position), flat(approach.heading));
        // On a bend before the junction the distance along the heading says little.
        let away = match heading.dot(body.forward) > 0.8 {
            true => to_line.dot(heading),
            false => to_line.length() * to_line.dot(body.forward).signum(),
        };
        let distance = away - body.half_length;
        if distance < -LINE_TOLERANCE {
            self.crossed = true;
            return None;
        }
        Some(Line { distance, light: lights.controller.state(index, lights.time) })
    }

    /// Whether the light holds the car. The choice at amber is made once.
    fn stops_for(&mut self, line: &Line, speed: f32) -> bool {
        if line.light == Light::Green {
            self.stops = None;
            return false;
        }
        if speed < STANDING {
            return true;
        }
        let hardest = match line.light {
            Light::Red => EMERGENCY,
            _ => self.style.amber,
        };
        let need = braking_needed(speed, 0.0, line.distance);
        *self.stops.get_or_insert(need <= hardest)
    }

    /// The speed for the next moments, or `None` when no junction governs the car and the original's stands.
    pub fn drive(&mut self, scene: &Scene<'_>, nav: &RoadNav) -> Option<f32> {
        let speed = scene.body.velocity.length();
        let line = self.line(scene);
        let obey = scene.lights.is_some_and(|l| l.obey);
        let leaving = self.pace.is_some() && (speed < RELEASE.min(scene.free * 0.7) || (obey && self.crossed));
        if !(line.is_some() || leaving || (obey && speed < SLOW)) {
            self.let_go();
            return None;
        }
        self.green = match line {
            Some(Line { light: Light::Green, .. }) => self.green + scene.dt,
            _ => 0.0,
        };
        let mut accel = self.style.cruise(speed, scene.free);
        self.waiting = line.is_some_and(|l| l.light != Light::Green);
        if let Some(line) = &line
            && (self.stops_for(line, speed) || self.lets_pass(scene, line, speed))
        {
            accel = accel.min(self.style.halt(speed, line.distance));
        }
        if self.crossed
            && let Some(room) = self.waits_inside(scene, speed)
        {
            accel = accel.min(self.style.halt(speed, room));
        }
        accel = accel.min(self.bend(&scene.body, speed));
        self.route.follow(&scene.body, nav, self.turn.as_ref());
        accel = accel.min(self.follow(scene, speed));
        self.stuck = match speed < STANDING && !self.waiting {
            true => self.stuck + scene.dt,
            false if speed > 2.0 => 0.0,
            false => self.stuck,
        };
        let pace = self.pace.get_or_insert_with(|| Pace::new(speed));
        pace.decide(accel, speed, scene.dt, &self.style);
        Some(pace.command())
    }

    /// The acceleration the turn ahead allows, until the car has nearly come round.
    fn bend(&self, body: &Body, speed: f32) -> f32 {
        let turn = self.turn.as_ref().filter(|turn| body.forward.dot(flat(turn.heading_out)) < 0.94);
        let Some((turn, slow)) = turn.and_then(|turn| Some((turn, crossing::turn_speed(turn)?))) else {
            return f32::INFINITY;
        };
        let room = (flat(turn.entry()) - flat(body.position)).dot(flat(turn.heading_in));
        self.style.bend(speed, slow, room)
    }

    /// Something other than the light keeps the car at the line. A car too close to stop for it carries on.
    fn lets_pass(&self, scene: &Scene<'_>, line: &Line, speed: f32) -> bool {
        let Some(turn) = &self.turn else { return false };
        if speed > STANDING && braking_needed(speed, 0.0, line.distance) > self.style.amber {
            return false;
        }
        let others = scene.others();
        let bodies = others.clone().map(|(body, _)| body);
        // The line opposite lies as far behind the junction as this one before it.
        let far = lines_apart(scene, turn).unwrap_or(0.0) - STOP_LINE_DISTANCE;
        (self.green < CLEARING && crossing::is_being_cleared(turn, bodies.clone(), far))
            || crossing::is_blocked(turn, bodies, scene.body.half_width)
            || crossing::gives_way(turn, others, self.green, &scene.body)
    }

    /// The metres left to stop inside the junction for a car that comes on, while that is still possible.
    fn waits_inside(&self, scene: &Scene<'_>, speed: f32) -> Option<f32> {
        let (turn, body) = (self.turn.as_ref()?, &scene.body);
        let to_entry = (flat(turn.entry()) - flat(body.position)).dot(flat(turn.heading_in));
        let room = to_entry + INSIDE - body.half_length;
        let can_stop = room > 0.0 && braking_needed(speed, 0.0, room) < EMERGENCY;
        if !can_stop {
            return None;
        }
        // The light has changed for both sides: whoever can still stop will, and this is the moment to clear the junction.
        let stops = lines_apart(scene, turn).filter(|_| has_changed(scene, turn));
        let others =
            scene.others().filter(|(other, _)| !stops.is_some_and(|line| crossing::can_stop(turn, other, line)));
        // Whoever stands at the line opposite does not come on.
        crossing::gives_way(turn, others, f32::INFINITY, body).then_some(room)
    }

    /// The acceleration the nearest car on the route allows.
    fn follow(&mut self, scene: &Scene<'_>, speed: f32) -> f32 {
        let body = &scene.body;
        let changed = self.crossed && self.turn.as_ref().is_some_and(|turn| has_changed(scene, turn));
        let patience = if changed { HURRY } else { PATIENCE };
        let patient = self.stuck < patience + self.style.reaction * 3.0;
        let nearest = scene
            .others()
            .filter(|(other, _)| other.position.distance_squared(body.position) < LEADER_REACH * LEADER_REACH)
            .filter_map(|(other, _)| self.route.meets(other, body.half_width))
            .filter(|hit| hit.same_way || patient)
            .min_by(|a, b| a.at.total_cmp(&b.at));
        self.in_lane = false;
        let Some(hit) = nearest else { return f32::INFINITY };
        let gap = hit.at - body.half_length;
        self.in_lane = hit.same_way && gap < QUEUE_REACH;
        self.style.behind(speed, gap, hit.speed)
    }

    /// The point to steer at while the car queues: its own lane, not the way round the car in front.
    pub fn steers_at(&self, body: &Body) -> Option<Vec3> {
        self.pace.filter(|_| self.in_lane)?;
        let ahead = body.half_length + (body.velocity.length() * 0.9).max(5.0);
        let point = self.route.point_from(flat(body.position), ahead)?;
        Some(Vec3::new(point.x, body.position.y, point.y))
    }

    /// The gas and the brake while a junction governs the car.
    pub fn pedals(&mut self, speed: f32, dt: f32) -> Option<(f32, f32)> {
        let pedals = self.pace.as_mut()?.pedals(speed, dt);
        Some((pedals.gas, pedals.brake))
    }

    /// Sets the indicator for the turn, the lane change or the crash (`crashed`) the car is in.
    pub fn signal(&mut self, body: &Body, crashed: bool) {
        if crashed {
            self.indicator.want(Some(Signal::Hazard));
            return;
        }
        let side = self.signalling.side(self.coming.as_ref().or(self.turn.as_ref()), body, &self.style);
        self.indicator.want(side.map(Signal::from));
    }

    pub fn step_indicator(&mut self, dt: f32) {
        self.indicator.step(dt, self.style.blink);
    }

    /// What is signalled and why: the switch, the turn (connector, side, metres to its entry) and the lane change.
    #[cfg(test)]
    pub fn survey(&self) -> String {
        let turn = self.turn.as_ref();
        format!(
            "{:?},{},{:?},{:?},{}",
            self.indicator.shown(),
            turn.map_or(-1, |turn| i32::from(turn.connector)),
            turn.and_then(|turn| turn.side),
            self.signalling.changes(),
            self.waiting
        )
    }

    /// Shows the indicators of `signal` lit all the time: a debug aid.
    pub fn hold_indicator(&mut self, signal: Option<Signal>) {
        self.indicator.hold(signal);
    }

    /// How bright the left and the right indicators are, 0 to 1; `None` for a side that does not signal.
    pub fn indicator_levels(&self) -> [Option<f32>; 2] {
        self.indicator.levels(self.style.blink)
    }
}

/// The light the car came in on is no longer green.
fn has_changed(scene: &Scene<'_>, turn: &Turn) -> bool {
    let own = scene.lights.and_then(|l| Some((l, l.controller.approach_on(turn.node, turn.segment)?)));
    own.is_some_and(|(lights, own)| lights.controller.state(own, lights.time) != Light::Green)
}

/// Where the cars that come on have to stop, metres from the turn's entry. `None` at a junction with no road opposite.
fn lines_apart(scene: &Scene<'_>, turn: &Turn) -> Option<f32> {
    let lights = scene.lights?;
    let own = lights.controller.approach_on(turn.node, turn.segment)?;
    let approaches = lights.controller.approaches();
    let opposite = approaches.iter().filter(|a| a.junction == approaches[own].junction);
    let opposite = opposite.filter(|a| a.heading.dot(turn.heading_in) < -0.7);
    opposite.map(|a| (a.stop_position - turn.entry()).dot(turn.heading_in)).reduce(f32::max)
}

/// The car is through the junction, or has lost it.
fn is_over(turn: &Turn, body: &Body) -> bool {
    let at = flat(body.position);
    let exit = flat(turn.path[turn.exit_from - 1]);
    let past = (at - flat(turn.entry())).dot(flat(turn.heading_in)) > 0.0;
    (past && (at - exit).dot(flat(turn.heading_out)) > 0.0) || at.distance(flat(turn.entry())) > LOST
}

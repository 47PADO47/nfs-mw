//! When a driver signals: for a real turn at a junction and for a real change of lane, and for nothing else.

use blackbox_roads::{Body, RandomSource, RoadNav, RoadNetwork, SplitMix, Turn, TurnSide};
use glam::Vec2;

use super::crossing::turn_speed;
use super::route::flat;
use super::style::Style;

/// Below this speed (m/s) a car stands, in a queue or at the line.
const STANDS: f32 = 1.0;
/// A driver who stands this near (metres) to the junction signals: the car has reached its queue.
const QUEUE: f32 = 45.0;
/// Metres to the junction beyond which nobody signals yet, whatever the speed.
const FARTHEST: f32 = 75.0;
/// The car has come round when it points this nearly (cosine) along the road it turned into: 18 degrees.
const COME_ROUND: f32 = 0.95;
/// Of a hundred turns, how many are not signalled at all, and how many so much (seconds) late.
const FORGETS: f32 = 0.03;
const LATE: f32 = 0.10;
const LATE_BY: f32 = 1.2;
/// Sideways metres from which a lane that ends or moves over is a change of lane. Lanes are 3.5 to 4 m wide.
const LANE_CHANGE: f32 = 2.2;
/// The share of the way over after which the driver switches off, and the longest road (metres) the move may take: a lane
/// that drifts over a longer one is just the road.
const CHANGED: f32 = 0.7;
const LONGEST_CHANGE: f32 = 130.0;
/// Farther than this (metres) from where the change begins the car has lost it.
const LOST: f32 = 150.0;

/// The lane ahead that the car has to move over to.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Change {
    side: TurnSide,
    from: Vec2,
    to: Vec2,
}

impl Change {
    /// The change the cursor makes on the segment it is on.
    fn of(net: &RoadNetwork, nav: &RoadNav) -> Option<Self> {
        let shift = nav.lane_shift(net);
        let (from, to) = (flat(nav.lane_line().start()), flat(nav.lane_line().end()));
        if shift.abs() < LANE_CHANGE || from.distance(to) > LONGEST_CHANGE {
            return None;
        }
        let side = match shift > 0.0 {
            true => TurnSide::Right,
            false => TurnSide::Left,
        };
        Some(Self { side, from, to })
    }

    /// The car is over, or it is not on its way there any more.
    fn is_done(&self, body: &Body) -> bool {
        let way = self.to - self.from;
        let gone = flat(body.position) - self.from;
        gone.dot(way) > CHANGED * way.length_squared()
            || body.forward.dot(way) < 0.5 * way.length()
            || gone.length() > LOST
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct Signalling {
    /// The connector of the turn that is being signalled: once on, it stays on until the car has come round.
    turn: Option<u16>,
    /// The segment last looked at for a change of lane.
    seen: Option<u16>,
    change: Option<Change>,
}

impl Signalling {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Notes a change of lane when the cursor comes onto a new road.
    pub fn look(&mut self, net: &RoadNetwork, nav: &RoadNav, body: &Body) {
        if self.change.is_some_and(|change| change.is_done(body)) {
            self.change = None;
        }
        // The first road is the one the car was put on, in its lane.
        if self.seen.replace(nav.segment).is_some_and(|seen| seen != nav.segment) {
            self.change = Change::of(net, nav).or(self.change);
        }
    }

    /// The side to signal now.
    pub fn side(&mut self, turn: Option<&Turn>, body: &Body, style: &Style) -> Option<TurnSide> {
        let turn = turn.filter(|turn| turn.side.is_some());
        self.turn = turn.filter(|turn| self.shows(turn, body, style)).map(|turn| turn.connector);
        match self.turn {
            Some(_) => turn.and_then(|turn| turn.side),
            None => self.change.map(|change| change.side),
        }
    }

    #[cfg(test)]
    pub fn changes(&self) -> Option<TurnSide> {
        self.change.map(|change| change.side)
    }

    fn shows(&self, turn: &Turn, body: &Body, style: &Style) -> bool {
        let ahead = (flat(turn.entry()) - flat(body.position)).dot(flat(turn.heading_in));
        let on = self.turn == Some(turn.connector);
        if ahead < 0.0 {
            // Inside the junction nobody starts to signal any more, except a driver who was late or appeared there.
            return body.forward.dot(flat(turn.heading_out)) < COME_ROUND;
        }
        if on {
            return true;
        }
        let Some(lead) = lead(turn, style) else { return false };
        let room = flat(turn.entry()).distance(flat(body.position)) - body.half_length;
        time_to(room, body.velocity.length(), turn).is_some_and(|time| time < lead)
    }
}

/// How many seconds before this turn this driver signals; `None` for the odd one who forgets.
fn lead(turn: &Turn, style: &Style) -> Option<f32> {
    let seed = u64::from(style.blink.to_bits()) ^ (u64::from(turn.connector) << 32);
    let draw = SplitMix(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)).next_f32();
    match draw {
        d if d < FORGETS => None,
        d if d < FORGETS + LATE => Some(style.signal_lead - LATE_BY),
        _ => Some(style.signal_lead),
    }
}

/// About how many seconds a car needs for the `room` metres to the junction while it slows down for the turn; none for a car
/// that stands in the queue there.
fn time_to(room: f32, speed: f32, turn: &Turn) -> Option<f32> {
    if room > FARTHEST {
        return None;
    }
    if speed < STANDS {
        return (room < QUEUE).then_some(0.0);
    }
    let there = turn_speed(turn).unwrap_or(speed).min(speed);
    Some(room.max(0.0) / ((speed + there) * 0.5))
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    /// North into the junction at the origin, out of it to the east.
    fn right_turn() -> Turn {
        Turn {
            segment: 0,
            node: 0,
            connector: 7,
            heading_in: Vec3::Z,
            heading_out: Vec3::X,
            side: Some(TurnSide::Right),
            path: vec![Vec3::ZERO, Vec3::new(3.0, 0.0, 8.0), Vec3::new(10.0, 0.0, 11.0), Vec3::new(14.0, 0.0, 11.0)],
            exit_from: 3,
        }
    }

    fn car(z: f32, forward: Vec2, speed: f32) -> Body {
        Body {
            position: Vec3::new(0.0, 0.0, z),
            velocity: Vec3::new(forward.x, 0.0, forward.y) * speed,
            forward,
            half_width: 0.9,
            half_length: 2.2,
        }
    }

    fn driver() -> Style {
        (0..).map(|entity| Style::new(entity, false)).find(|s| lead(&right_turn(), s) == Some(s.signal_lead)).unwrap()
    }

    #[test]
    fn the_start_goes_by_time_so_it_is_nearer_at_low_speed() {
        let (turn, style) = (right_turn(), driver());
        let starts = |speed: f32| {
            (0..900).rev().map(|i| i as f32 * 0.1).find(|room| {
                Signalling::default().side(Some(&turn), &car(-room - 2.2, Vec2::Y, speed), &style).is_some()
            })
        };
        let (fast, slow) = (starts(15.0).unwrap(), starts(5.0).unwrap());
        assert!((25.0..45.0).contains(&fast) && (10.0..19.0).contains(&slow), "{fast} m and {slow} m");
    }

    #[test]
    fn a_car_signals_from_its_queue_and_not_on_the_way_to_it() {
        let (turn, style) = (right_turn(), driver());
        let mut signals = Signalling::default();
        assert_eq!(signals.side(Some(&turn), &car(-36.0, Vec2::Y, 6.0), &style), None);
        assert_eq!(signals.side(Some(&turn), &car(-30.0, Vec2::Y, 0.1), &style), Some(TurnSide::Right));
        assert_eq!(signals.side(Some(&turn), &car(-24.0, Vec2::Y, 3.0), &style), Some(TurnSide::Right), "it stays on");
    }

    #[test]
    fn it_ends_when_the_car_has_come_round() {
        let (turn, style) = (right_turn(), driver());
        let mut signals = Signalling::default();
        assert!(signals.side(Some(&turn), &car(4.0, Vec2::new(0.5, 0.86), 6.0), &style).is_some());
        assert_eq!(signals.side(Some(&turn), &car(10.0, Vec2::new(0.97, 0.24), 6.0), &style), None);
    }

    #[test]
    fn a_way_straight_on_is_never_signalled() {
        let straight = Turn { side: None, heading_out: Vec3::Z, ..right_turn() };
        assert_eq!(Signalling::default().side(Some(&straight), &car(-5.0, Vec2::Y, 0.0), &driver()), None);
    }
}

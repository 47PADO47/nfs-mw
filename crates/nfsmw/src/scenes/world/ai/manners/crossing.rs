//! Giving way at a green light: the way out has to be free, and a left turn waits for the traffic that comes on.

use blackbox_roads::{Body, Turn, TurnSide};

use super::follow::braking_needed;
use super::route::{Route, flat};

/// Slower than this (m/s) a car in the junction is stuck there.
const STUCK: f32 = 1.5;
/// Metres beyond and before the junction's entry in which a car that comes on counts.
const ONCOMING_REACH: f32 = 130.0;
const ONCOMING_PASSED: f32 = -6.0;
const ONCOMING_SIDE: f32 = 18.0;
/// The cosine to this car's way below which another one is across it.
const ACROSS: f32 = 0.85;
/// A car that comes on and can stop for its light with less braking than this (m/s squared) will.
const AMBER_BRAKING: f32 = 4.5;
/// Seconds a left turn wants to be out of the way before the car that comes on is there.
const SPARE: f32 = 0.7;
/// What a car is taken to speed up by (m/s squared), and what one that comes on speeds up to (m/s).
const PICK_UP: f32 = 2.0;
const ONCOMING_SPEED: f32 = 17.0;
/// A car standing at the light opposite is about to come on for this long after the light turned green (seconds), when it
/// stands within this many metres.
const START_TIME: f32 = 4.0;
const START_REACH: f32 = 45.0;

/// The sideways acceleration (m/s squared) a driver takes a turn with, and the speeds (m/s) it stays between.
const SIDEWAYS: f32 = 3.0;
const TURN_SPEED: (f32, f32) = (4.0, 12.0);
/// A way that bends less than this (radians) needs no slowing down.
const BEND: f32 = 0.35;

/// Metres through the junction.
fn through(turn: &Turn) -> f32 {
    turn.path[..turn.exit_from].windows(2).map(|p| flat(p[0]).distance(flat(p[1]))).sum()
}

/// The speed a turn is taken at, `None` for one that is nearly straight.
pub(super) fn turn_speed(turn: &Turn) -> Option<f32> {
    let angle = turn.heading_in.angle_between(turn.heading_out);
    let length = through(turn);
    (angle > BEND).then(|| (SIDEWAYS * length / angle).sqrt().clamp(TURN_SPEED.0, TURN_SPEED.1))
}

/// Something stands on the way through the junction or just behind it.
pub(super) fn is_blocked<'a>(turn: &Turn, others: impl Iterator<Item = &'a Body>, half_width: f32) -> bool {
    let through = Route::of(turn.path.iter().copied());
    others.filter(|b| b.velocity.length() < STUCK).any(|b| through.meets(b, half_width).is_some())
}

/// A car of the other road is still in the junction ahead: nearer than the far side, and across this car's way.
pub(super) fn is_being_cleared<'a>(turn: &Turn, mut others: impl Iterator<Item = &'a Body>, far: f32) -> bool {
    let (entry, way) = (flat(turn.entry()), flat(turn.heading_in));
    others.any(|body| {
        let from = flat(body.position) - entry;
        let inside = (0.0..far).contains(&from.dot(way)) && from.perp_dot(way).abs() < far * 0.5;
        inside && body.forward.dot(way).abs() < ACROSS
    })
}

/// Seconds until a car at `speed` that speeds up to `top` has covered `room` metres.
fn arrival(room: f32, speed: f32, top: f32) -> f32 {
    let top = speed.max(top);
    let rise = (top - speed) / PICK_UP;
    let risen = (speed + top) * 0.5 * rise;
    match room > risen {
        true => rise + (room - risen) / top,
        false => ((speed * speed + 2.0 * PICK_UP * room.max(0.0)).sqrt() - speed) / PICK_UP,
    }
}

/// Whether a car that comes on can stop for its light, at a line `line` metres from the turn's entry.
pub(super) fn can_stop(turn: &Turn, other: &Body, line: f32) -> bool {
    let away = (flat(other.position) - flat(turn.entry())).dot(flat(turn.heading_in)) - other.half_length;
    away > line - 1.0 && braking_needed(other.velocity.length(), 0.0, away - line) < AMBER_BRAKING
}

/// Whether a left `turn` has to let one of `others` pass first. Each comes with the side it signals. `green` is how long
/// the light has been green, `me` the car that turns.
pub(super) fn gives_way<'a>(
    turn: &Turn,
    mut others: impl Iterator<Item = (&'a Body, Option<TurnSide>)>,
    green: f32,
    me: &Body,
) -> bool {
    if turn.side != Some(TurnSide::Left) {
        return false;
    }
    let (entry, way) = (flat(turn.entry()), flat(turn.heading_in));
    let slow = turn_speed(turn).unwrap_or(TURN_SPEED.1);
    let to_clear = (entry - flat(me.position)).dot(way) + me.half_length + through(turn);
    let need = arrival(to_clear, me.velocity.length().min(slow), slow) + SPARE;
    // The ways cross on the far half of the junction, nearer to the car that comes on.
    let depth = (flat(turn.path[turn.exit_from - 1]) - entry).dot(way).max(0.0);
    others.any(|(body, side)| {
        if body.forward.dot(way) > -0.7 || side == Some(TurnSide::Left) {
            return false;
        }
        let from = flat(body.position) - entry;
        let away = from.dot(way);
        if !(ONCOMING_PASSED..ONCOMING_REACH).contains(&away) || from.perp_dot(way).abs() > ONCOMING_SIDE {
            return false;
        }
        let speed = body.velocity.length();
        match speed < STUCK {
            true => green < START_TIME && away < START_REACH,
            false => arrival(away - depth, speed, ONCOMING_SPEED) < need,
        }
    })
}

#[cfg(test)]
mod tests {
    use glam::{Vec2, Vec3};

    use super::*;

    /// Driving north, turning west over a 20 m wide junction.
    fn left() -> Turn {
        Turn {
            segment: 0,
            node: 0,
            connector: 1,
            heading_in: Vec3::Z,
            heading_out: Vec3::NEG_X,
            side: Some(TurnSide::Left),
            path: vec![
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(0.0, 0.0, 9.0),
                Vec3::new(-8.0, 0.0, 12.0),
                Vec3::new(-20.0, 0.0, 12.0),
            ],
            exit_from: 3,
        }
    }

    fn southbound(z: f32, speed: f32) -> Body {
        Body {
            position: Vec3::new(-2.0, 0.0, z),
            velocity: Vec3::NEG_Z * speed,
            forward: Vec2::NEG_Y,
            half_width: 0.9,
            half_length: 2.2,
        }
    }

    /// The car that wants to turn, just before the junction.
    fn waiting(speed: f32) -> Body {
        let forward = Vec2::Y;
        Body { position: Vec3::new(2.0, 0.0, -5.0), velocity: Vec3::Z * speed, forward, ..southbound(0.0, 0.0) }
    }

    #[test]
    fn a_left_turn_waits_for_a_car_that_comes_on_and_takes_a_gap() {
        let yields =
            |z, speed, side| gives_way(&left(), [(&southbound(z, speed), side)].into_iter(), 10.0, &waiting(8.0));
        assert!(yields(40.0, 12.0, None));
        assert!(!yields(110.0, 12.0, None), "far enough away");
        assert!(yields(30.0, 3.0, None), "it has just started and speeds up");
        assert!(!yields(40.0, 12.0, Some(TurnSide::Left)), "both turn left and pass each other");
        assert!(!yields(-10.0, 12.0, None), "already past");
        assert!(!yields(30.0, 0.0, None), "it stands and does not come");
        let straight = Turn { side: None, ..left() };
        assert!(!gives_way(&straight, [(&southbound(40.0, 12.0), None)].into_iter(), 10.0, &waiting(8.0)));
    }

    #[test]
    fn a_tight_turn_is_slower_than_a_wide_one_and_straight_on_is_free() {
        let wide = turn_speed(&left()).unwrap();
        let corner = vec![Vec3::ZERO, Vec3::new(1.5, 0.0, 4.5), Vec3::new(6.0, 0.0, 6.0)];
        let tight = turn_speed(&Turn { path: corner, heading_out: Vec3::X, ..left() }).unwrap();
        assert!((4.0..5.0).contains(&tight) && (5.5..9.0).contains(&wide), "{tight} {wide}");
        assert_eq!(turn_speed(&Turn { heading_out: Vec3::Z, ..left() }), None);
    }

    #[test]
    fn a_car_far_from_its_line_can_stop_and_one_beyond_it_cannot() {
        let stops = |z, speed| can_stop(&left(), &southbound(z, speed), 30.0);
        assert!(stops(60.0, 12.0) && stops(33.0, 1.0));
        assert!(!stops(40.0, 12.0) && !stops(25.0, 12.0));
    }

    #[test]
    fn a_junction_is_clear_when_the_other_road_has_left_it() {
        let across = |x, forward| Body { position: Vec3::new(x, 0.0, 10.0), forward, ..southbound(0.0, 4.0) };
        let cleared = |body: Body| is_being_cleared(&left(), [&body].into_iter(), 24.0);
        assert!(cleared(across(3.0, Vec2::X)));
        assert!(!cleared(across(16.0, Vec2::X)), "it waits at its own line or has left");
        assert!(!cleared(across(-2.0, Vec2::NEG_Y)), "it comes the other way");
    }

    #[test]
    fn a_left_turn_lets_the_car_opposite_start_first() {
        assert!(gives_way(&left(), [(&southbound(30.0, 0.0), None)].into_iter(), 1.0, &waiting(0.0)));
    }

    #[test]
    fn a_car_standing_on_the_way_out_blocks_and_a_moving_one_does_not() {
        let on_exit = |speed| Body { position: Vec3::new(-16.0, 0.0, 12.0), ..southbound(0.0, speed) };
        assert!(is_blocked(&left(), [&on_exit(0.0)].into_iter(), 0.9));
        assert!(!is_blocked(&left(), [&on_exit(8.0)].into_iter(), 0.9));
        assert!(!is_blocked(&left(), [&southbound(30.0, 0.0)].into_iter(), 0.9), "it waits at its own line");
    }
}

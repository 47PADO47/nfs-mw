//! Speed near a junction: an acceleration for what is ahead, and the pedals that carry it out.

use super::style::Style;
use crate::scenes::world::StateHasher;

/// Below this speed (m/s) a car stands.
pub(super) const STANDING: f32 = 0.4;
/// A standing car waits for at least this much room (metres) beyond the gap it keeps, instead of inching forward.
const START_ROOM: f32 = 1.2;
/// The hardest braking a driver asks for, m/s squared.
const HARDEST: f32 = 9.0;
/// Below this speed (m/s) a stop ends gently: a few decimetres further rather than a jolt. The gaps leave room for that.
const LAST_METRES: f32 = 3.0;
const GENTLE: f32 = 1.3;
/// The share of the preferred braking at which a driver starts to brake.
const BRAKE_POINT: f32 = 0.85;
/// Seconds before a red light at which a driver stops accelerating towards it.
const COAST: f32 = 6.0;
/// The following distance control: metres and metres per second to m/s squared.
const GAP_GAIN: f32 = 0.25;
const SPEED_GAIN: f32 = 0.7;
/// The pedals: braking (m/s squared) of a full pedal, and pedal per m/s the car is off the speed asked for.
const FULL_BRAKE: f32 = 10.0;
const BRAKE_GAIN: f32 = 0.3;
const GAS_BASE: f32 = 0.1;
const GAS_PER_ACCEL: f32 = 0.2;
const GAS_GAIN: f32 = 0.5;
const MOST_GAS: f32 = 0.9;
const HOLD_BRAKE: f32 = 0.7;
/// How far (m/s) the speed asked for may run from the real one.
const LEASH: f32 = 1.5;

/// The constant braking that takes a car from `speed` to `target` in `room` metres.
pub(super) fn braking_needed(speed: f32, target: f32, room: f32) -> f32 {
    ((speed * speed - target * target).max(0.0) / (2.0 * room.max(0.05))).min(HARDEST)
}

impl Style {
    fn soften(&self, need: f32, speed: f32) -> f32 {
        match speed < LAST_METRES {
            true => need.min(self.decel * GENTLE),
            false => need,
        }
    }

    /// Towards the free speed `want`.
    pub fn cruise(&self, speed: f32, want: f32) -> f32 {
        ((want - speed) * 0.8).clamp(-self.decel, self.accel)
    }

    /// Down to `turn` (m/s) for a bend that starts in `room` metres; 0 or less inside it.
    pub fn bend(&self, speed: f32, turn: f32, room: f32) -> f32 {
        let room = room.max(0.0);
        let ease = self.decel * BRAKE_POINT;
        let need = braking_needed(speed, turn, room.max(1.0));
        match need > ease {
            true => -need.min(self.decel * GENTLE),
            false => self.cruise(speed, (turn * turn + 2.0 * ease * room).sqrt()),
        }
    }

    /// Behind something `gap` metres ahead that moves at `other` along the road.
    pub fn behind(&self, speed: f32, gap: f32, other: f32) -> f32 {
        let room = gap - self.gap;
        if speed < STANDING && other < 0.5 && room < START_ROOM {
            return -1.0;
        }
        let keep = GAP_GAIN * (room - self.headway * speed) + SPEED_GAIN * (other - speed);
        let keep = keep.max(-self.decel);
        let need = braking_needed(speed, other, room);
        match need > self.decel * BRAKE_POINT {
            true => keep.min(-self.soften(need, speed)),
            false => keep,
        }
    }

    /// To a stand at a line `distance` metres ahead of the car's front.
    pub fn halt(&self, speed: f32, distance: f32) -> f32 {
        let room = distance - self.short;
        if speed < STANDING && room < START_ROOM {
            return -1.0;
        }
        let need = braking_needed(speed, 0.0, room);
        match need > self.decel * BRAKE_POINT {
            true => -self.soften(need, speed),
            false if room < speed * COAST => 0.0,
            false => self.accel,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Pedals {
    pub gas: f32,
    pub brake: f32,
}

/// The speed control of a car that a junction governs. The original's traffic pedals are full gas, full brake or
/// nothing, which is a jerk at every stop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Pace {
    /// The speed asked for now, m/s; it moves with `accel`.
    command: f32,
    accel: f32,
    /// The car stands on the brake.
    pub hold: bool,
    /// Seconds until a driver who sees the way free moves off.
    react: f32,
    braking: bool,
}

impl Pace {
    pub fn new(speed: f32) -> Self {
        Self { command: speed.max(0.0), accel: 0.0, hold: false, react: 0.0, braking: false }
    }

    /// Takes the acceleration of a new decision, `dt` seconds after the last one.
    pub fn decide(&mut self, accel: f32, speed: f32, dt: f32, style: &Style) {
        self.accel = accel;
        if accel <= 0.05 {
            if speed < STANDING {
                self.hold = true;
                self.react = style.reaction;
            }
            return;
        }
        self.react -= dt;
        if self.react <= 0.0 {
            self.hold = false;
        }
    }

    pub fn hash_into(&self, hash: &mut StateHasher) {
        hash.f32(self.command);
        hash.f32(self.accel);
        hash.f32(self.react);
        hash.bool(self.hold);
        hash.bool(self.braking);
    }

    pub fn command(&self) -> f32 {
        match self.hold {
            true => 0.0,
            false => self.command,
        }
    }

    pub fn pedals(&mut self, speed: f32, dt: f32) -> Pedals {
        if self.hold {
            self.command = 0.0;
            return Pedals { gas: 0.0, brake: HOLD_BRAKE };
        }
        self.command = (self.command + self.accel * dt).clamp(speed - LEASH, speed + LEASH).max(0.0);
        let off = self.command - speed;
        // Two thresholds, so that the brake and its lamps do not flicker.
        self.braking = match self.braking {
            true => self.accel < -0.1 || off < -0.3,
            false => self.accel < -0.5 || off < -0.9,
        };
        if self.braking {
            let brake = (-self.accel).max(0.0) / FULL_BRAKE - BRAKE_GAIN * off;
            return Pedals { gas: 0.0, brake: brake.clamp(0.03, 1.0) };
        }
        let gas = GAS_BASE + GAS_PER_ACCEL * self.accel + GAS_GAIN * off;
        Pedals { gas: gas.clamp(0.0, MOST_GAS), brake: 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// A car whose acceleration follows its pedals, decided six times a second. Returns the furthest it got and the
    /// hardest it braked.
    fn run(seconds: f32, speed: &mut f32, mut decide: impl FnMut(f32, f32) -> f32) -> (f32, f32) {
        let style = Style::new(1, false);
        let (mut pace, mut at, mut hardest) = (Pace::new(*speed), 0.0, 0.0_f32);
        for step in 0..(seconds / DT) as usize {
            if step % 10 == 0 {
                pace.decide(decide(at, *speed), *speed, 10.0 * DT, &style);
            }
            let pedals = pace.pedals(*speed, DT);
            let accel = pedals.gas * 5.0 - pedals.brake * 9.0 - 0.3;
            hardest = hardest.max(-accel * f32::from(u8::from(*speed > 1.0)));
            *speed = (*speed + accel * DT).max(0.0);
            at += *speed * DT;
        }
        (at, hardest)
    }

    #[test]
    fn a_car_stops_short_of_the_line_without_a_jerk() {
        for entity in 0..40 {
            let style = Style::new(entity, false);
            let mut speed = 15.6;
            let (at, hardest) = run(20.0, &mut speed, |at, v| style.cruise(v, 15.6).min(style.halt(v, 80.0 - at)));
            assert!(speed < 0.05 && at < 80.0 && at > 76.0, "{entity}: {at} m, {speed} m/s");
            assert!(hardest < 4.5, "{entity}: braked at {hardest}");
        }
    }

    #[test]
    fn a_car_has_slowed_down_where_the_bend_begins() {
        for entity in 0..40 {
            let style = Style::new(entity, false);
            let mut speed = 15.6;
            let mut entered = None;
            run(12.0, &mut speed, |at, v| {
                if at > 80.0 {
                    entered.get_or_insert(v);
                }
                style.cruise(v, 15.6).min(style.bend(v, 5.0, 80.0 - at))
            });
            assert!(entered.is_some_and(|v| (3.5..6.5).contains(&v)), "{entity}: {entered:?}");
        }
    }

    #[test]
    fn a_car_far_from_a_red_line_drives_up_to_it() {
        let style = Style::new(3, false);
        let mut speed = 0.0;
        let (at, _) = run(30.0, &mut speed, |at, v| style.cruise(v, 15.6).min(style.halt(v, 40.0 - at)));
        assert!(speed < 0.05 && at > 36.0 && at < 40.0, "{at}");
    }

    #[test]
    fn a_car_stops_behind_a_standing_one_and_follows_when_it_leaves() {
        for entity in 0..40 {
            let style = Style::new(entity, false);
            let mut speed = 15.6;
            let (at, _) = run(20.0, &mut speed, |at, v| style.cruise(v, 15.6).min(style.behind(v, 70.0 - at, 0.0)));
            assert!(speed < 0.05 && (65.0..69.5).contains(&at), "{entity}: {at}");
        }
    }

    #[test]
    fn drivers_move_off_at_different_moments() {
        let delay = |entity| {
            let style = Style::new(entity, false);
            let mut pace = Pace::new(0.0);
            pace.decide(-1.0, 0.0, 0.1, &style);
            (0..).find(|_| {
                pace.decide(1.0, 0.0, 0.1, &style);
                !pace.hold
            })
        };
        let delays: std::collections::BTreeSet<_> = (0..20).map(delay).collect();
        assert!(delays.len() > 4, "{delays:?}");
    }
}

//! What the cluster remembers between frames. The theme builds a new cluster component every frame, so the state that
//! animates over time lives here, in a cell the [`CustomFeedCell`](super::super::CustomFeedCell) carries and every clone
//! of it shares: the rev bar's spring, the nitrous charge's spring, the nitrous and shift-cue pulses, and how long
//! the speedbreaker has rested full.
//!
//! The memory is stepped once per frame: a second layout in the same frame (the same `elapsed_s`) reads it without
//! stepping again, so a frame laid out twice does not run the springs twice.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::super::feed::CustomFeed;
use super::super::tokens::{Motion, ramp};
use super::revs::rev_fraction;

/// The angular frequency times the 2% settling time of a critically damped spring: `(1 + x) e^-x = 0.02` at
/// `x = 5.834`. A spring that settles in `t` seconds has an angular frequency of `SETTLE_2PC / t`.
pub const SETTLE_2PC: f32 = 5.834;
/// How long the speedbreaker rests full in free roam before its bar hides, in seconds.
pub const SPEEDBREAKER_HIDE_S: f32 = 3.0;
/// The speedbreaker counts as full from this charge.
const SPEEDBREAKER_FULL: f32 = 0.999;
/// A charge is full again after it has been under the first, and spent once it is under the second.
const USED: f32 = 0.97;
const SPENT: f32 = 0.005;
/// How long the moment a charge is full again or spent takes, seconds.
const MOMENT_S: f32 = 0.50;
/// How long what was just spent stays behind, seconds: the settling time of the trail.
const TRAIL_S: f32 = 0.90;

/// How fast a charge has to rise, in charges a second, to count as refilling.
const REFILLS: f32 = 0.004;

/// A critically damped spring following a target: it reaches it as fast as it can without passing it. Integrated with
/// the exact solution, so any frame time is stable and a step from rest never overshoots.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring {
    /// Where the spring is; `None` before its first step, which starts it on the target.
    value: Option<f32>,
    velocity: f32,
}

impl Spring {
    /// Moves the spring `dt` seconds towards `target`, with a 2% settling time of `settle` seconds, and returns where
    /// it is. The first step starts it on the target; a spring with no settling time snaps to it.
    pub fn step(&mut self, target: f32, dt: f32, settle: f32) -> f32 {
        let Some(value) = self.value else { return self.snap(target) };
        if !target.is_finite() || !dt.is_finite() || dt <= 0.0 {
            return value;
        }
        if settle.is_nan() || settle <= 0.0 {
            return self.snap(target);
        }
        let omega = SETTLE_2PC / settle;
        let offset = value - target;
        let c = self.velocity + omega * offset;
        let decay = (-omega * dt).exp();
        let offset = (offset + c * dt) * decay;
        self.velocity = (self.velocity - omega * c * dt) * decay;
        self.value = Some(target + offset);
        target + offset
    }

    /// Where the spring is, or `None` before its first step.
    pub fn value(&self) -> Option<f32> {
        self.value
    }

    /// Whether the spring is on its way up faster than a charge at rest moves.
    pub fn rising(&self) -> bool {
        self.velocity > REFILLS
    }

    fn snap(&mut self, target: f32) -> f32 {
        self.value = Some(target);
        self.velocity = 0.0;
        target
    }
}

/// A one-shot pulse on the rising edge of a condition: it starts when the condition turns on and does not start again
/// until the condition has been off.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pulse {
    on: bool,
    started: Option<f32>,
}

impl Pulse {
    /// Follows the condition `on` at `now` (seconds on the frame clock). Returns `true` when this step started a pulse.
    pub fn follow(&mut self, on: bool, now: f32) -> bool {
        let rising = on && !self.on;
        self.on = on;
        if rising {
            self.started = Some(now);
        }
        rising
    }

    /// How strong the pulse is at `now`, 0 to 1. With motion it falls from 1 to 0 over `motion.pulse`; under motion
    /// reduction it is a static highlight, 1 for that long. 0 once the pulse is over, or before any pulse.
    pub fn level(&self, now: f32, motion: &Motion) -> f32 {
        let Some(started) = self.started else { return 0.0 };
        let age = now - started;
        if age < 0.0 || age >= motion.pulse {
            return 0.0;
        }
        match motion.pulse_moves {
            true => 1.0 - ramp(age, motion.pulse),
            false => 1.0,
        }
    }
}

/// Something that happens to a charge once and is soon over.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Moment {
    #[default]
    Past,
    /// How far it is, 0 to 1.
    Running(f32),
    /// It is on, with nothing moving (motion reduction).
    Held,
}

/// How a charge got to where it is: what it had a moment ago, and when it was last full again or spent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spending {
    before: Option<f32>,
    trail: Spring,
    used: bool,
    ready: Option<f32>,
    spent: Option<f32>,
}

impl Spending {
    /// Follows `charge` (0 to 1) to the frame at `now`, `dt` seconds after the last.
    fn follow(&mut self, charge: f32, now: f32, dt: f32) {
        let before = self.before.replace(charge).unwrap_or(charge);
        // A trail stays behind only what goes down.
        match self.trail.value().is_some_and(|trail| trail > charge) {
            true => self.trail.step(charge, dt, TRAIL_S),
            false => self.trail.snap(charge),
        };
        self.used |= charge < USED;
        if charge >= SPEEDBREAKER_FULL && std::mem::take(&mut self.used) {
            self.ready = Some(now);
        }
        if charge <= SPENT && before > SPENT {
            self.spent = Some(now);
        }
    }

    fn trail(&self) -> f32 {
        self.trail.value().unwrap_or_default()
    }

    fn moment(at: Option<f32>, now: f32, motion: &Motion) -> Moment {
        let Some(age) = at.map(|at| now - at).filter(|age| (0.0..MOMENT_S).contains(age)) else { return Moment::Past };
        match motion.pulse_moves {
            true => Moment::Running(age / MOMENT_S),
            false => Moment::Held,
        }
    }
}

/// The cluster's state between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Memory {
    /// The frame clock of the last step; `None` before the first.
    frame: Option<f32>,
    /// The share of the rev bar that is lit, 0 to 1.
    pub revs: Spring,
    /// The nitrous charge the bar shows, 0 to 1.
    pub nos: Spring,
    /// The speedbreaker's charge, followed only to tell whether it refills.
    pub speedbreaker: Spring,
    /// What is spent of both, and when they are full again.
    nos_spending: Spending,
    speedbreaker_spending: Spending,
    /// The nitrous activation, on the rising edge of the burn.
    pub nos_pulse: Pulse,
    /// The start of a shift cue.
    pub cue_pulse: Pulse,
    /// Since when the speedbreaker has rested full in free roam; `None` while it is not.
    speedbreaker_full_since: Option<f32>,
}

/// What the memory shows this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Presented {
    /// The smoothed share of the rev bar, 0 to 1.
    pub revs: f32,
    /// The smoothed nitrous charge, 0 to 1.
    pub nos: f32,
    /// The nitrous and the speedbreaker are filling up again.
    pub nos_refilling: bool,
    pub speedbreaker_refilling: bool,
    /// The nitrous activation pulse, 0 to 1 ([`Pulse::level`]).
    pub nos_pulse: f32,
    /// What the charges had a moment ago, 0 to 1.
    pub nos_trail: f32,
    pub speedbreaker_trail: f32,
    /// A charge that is full again, and one that has run out.
    pub nos_ready: Moment,
    pub nos_spent: Moment,
    pub speedbreaker_ready: Moment,
    pub speedbreaker_spent: Moment,
    /// The shift cue's start pulse, 0 to 1.
    pub cue_pulse: f32,
    /// The speedbreaker has rested full in free roam long enough to hide.
    pub speedbreaker_hidden: bool,
}

impl Memory {
    /// Steps the memory to `feed`'s frame, with the shift cue `cue` (worked out from the same frame), and returns what it
    /// shows. A second call for the same frame does not step again.
    pub fn step(&mut self, feed: &CustomFeed, cue: bool) -> Presented {
        let now = feed.elapsed_s;
        if self.frame != Some(now) {
            self.frame = Some(now);
            self.advance(feed, cue);
        }
        self.presented(feed)
    }

    fn advance(&mut self, feed: &CustomFeed, cue: bool) {
        let hud = &feed.hud;
        let now = feed.elapsed_s;
        let settle = Motion::for_settings(&feed.settings).speed_spring;
        // The perfect start is judged on the revs of the frame, so on the line the row does not trail them.
        let revs_settle = match hud.telemetry.launch_band {
            Some(_) => 0.0,
            None => settle,
        };
        self.revs.step(rev_fraction(hud), feed.delta_s, revs_settle);
        self.nos.step(hud.nos.clamp(0.0, 1.0), feed.delta_s, settle);
        self.speedbreaker.step(hud.speedbreaker.clamp(0.0, 1.0), feed.delta_s, settle);
        self.nos_spending.follow(hud.nos.clamp(0.0, 1.0), now, feed.delta_s);
        self.speedbreaker_spending.follow(hud.speedbreaker.clamp(0.0, 1.0), now, feed.delta_s);
        self.nos_pulse.follow(hud.has_nos && hud.telemetry.nos_burning, now);
        self.cue_pulse.follow(cue, now);
        let free_roam = hud.race.is_none() && hud.pursuit.is_none();
        let resting = free_roam && hud.speedbreaker >= SPEEDBREAKER_FULL && !hud.speedbreaker_active;
        self.speedbreaker_full_since = match resting {
            true => Some(self.speedbreaker_full_since.unwrap_or(now)),
            false => None,
        };
    }

    fn presented(&self, feed: &CustomFeed) -> Presented {
        let now = feed.elapsed_s;
        let motion = Motion::for_settings(&feed.settings);
        let moment = |at| Spending::moment(at, now, &motion);
        Presented {
            nos_trail: self.nos_spending.trail(),
            speedbreaker_trail: self.speedbreaker_spending.trail(),
            nos_ready: moment(self.nos_spending.ready),
            nos_spent: moment(self.nos_spending.spent),
            speedbreaker_ready: moment(self.speedbreaker_spending.ready),
            speedbreaker_spent: moment(self.speedbreaker_spending.spent),
            revs: self.revs.value().unwrap_or_else(|| rev_fraction(&feed.hud)),
            nos: self.nos.value().unwrap_or(feed.hud.nos.clamp(0.0, 1.0)),
            nos_refilling: self.nos.rising(),
            speedbreaker_refilling: self.speedbreaker.rising(),
            nos_pulse: self.nos_pulse.level(now, &motion),
            cue_pulse: self.cue_pulse.level(now, &motion),
            speedbreaker_hidden: self.speedbreaker_full_since.is_some_and(|since| now - since >= SPEEDBREAKER_HIDE_S),
        }
    }
}

/// The shared memory cell. Clones share one memory, as clones of the feed cell share one feed.
#[derive(Clone, Debug, Default)]
pub struct ClusterMemory {
    memory: Arc<Mutex<Memory>>,
}

impl ClusterMemory {
    /// Steps the memory to `feed`'s frame (once per frame) and returns what it shows; see [`Memory::step`].
    pub fn step(&self, feed: &CustomFeed, cue: bool) -> Presented {
        self.lock().step(feed, cue)
    }

    /// The memory lock. A poisoned lock still holds a whole memory, so the poison is ignored.
    fn lock(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

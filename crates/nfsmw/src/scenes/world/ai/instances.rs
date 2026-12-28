//! The vehicles the traffic manager owns but has off the road, and how fast it may make new ones.
//! Spec: `docs/specs/traffic-race-population.md` sections 2 and 3.

use super::car::AiCar;
use super::{TrafficWorld, car::Role};
use crate::scenes::world::StateHasher;

/// A car that left the road: it is used again for the same model.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Idle {
    model: String,
    /// The vehicle slots it holds: two with a trailer.
    slots: usize,
}

/// The idle cars, the oldest first, and the seconds since the last new one was made.
#[derive(Debug, Clone, Default)]
pub(super) struct Instances {
    idle: Vec<Idle>,
    since_new: f32,
}

impl Instances {
    pub(super) fn advance(&mut self, dt: f32) {
        self.since_new += dt;
    }

    /// A car of `model` left the road. No more than `limit` slots stay idle.
    pub(super) fn park(&mut self, model: &str, slots: usize, limit: usize) {
        self.idle.push(Idle { model: model.to_ascii_lowercase(), slots });
        self.make_room(limit);
    }

    /// Takes a car of `model` for the road: an idle one, else a new one when the last new one is more than `interval`
    /// seconds old. A new one takes `slots` and gives up idle cars, so that they and the `active` ones stay within `limit`.
    pub(super) fn take(&mut self, model: &str, slots: usize, active: usize, limit: usize, interval: f32) -> bool {
        if let Some(at) = self.idle.iter().position(|idle| idle.model.eq_ignore_ascii_case(model)) {
            self.idle.remove(at);
            return true;
        }
        if self.since_new <= interval {
            return false;
        }
        self.since_new = 0.0;
        self.make_room(limit.saturating_sub(active + slots));
        true
    }

    fn make_room(&mut self, limit: usize) {
        let mut held: usize = self.idle.iter().map(|idle| idle.slots).sum();
        while held > limit {
            held -= self.idle.remove(0).slots;
        }
    }

    /// Gives up every idle car. The clock of the new ones runs on.
    pub(super) fn release(&mut self) {
        self.idle.clear();
    }

    pub(super) fn idle(&self) -> usize {
        self.idle.len()
    }

    pub(super) fn hash_into(&self, hash: &mut StateHasher) {
        hash.f32(self.since_new);
        hash.u64(self.idle.len() as u64);
        for idle in &self.idle {
            hash.u64(idle.model.len() as u64);
            hash.bytes(idle.model.as_bytes());
        }
    }
}

/// Whether the car is one of the manager's: neither police nor a racer.
pub(super) fn is_ambient(car: &AiCar) -> bool {
    matches!(car.role, Role::Traffic) && !car.is_police() && !car.is_parked()
}

impl TrafficWorld {
    /// The manager makes cars at the original's pace. A budget the original cannot hold, a common fill and a faster
    /// replenishment are enhancements, which that pace would undo **[ours]**.
    pub(super) fn native_instances(&self) -> bool {
        self.target <= crate::settings::DEFAULT_TRAFFIC as usize
            && !self.policy.common_fill
            && self.policy.common_rate_percent == 100
    }

    /// Keeps the cars that were recycled this tick for later (`(model, slots)`).
    pub(super) fn park_instances(&mut self, left: Vec<(String, usize)>) {
        if !self.native_instances() {
            self.instances.release();
            return;
        }
        for (model, slots) in left {
            self.instances.park(&model, slots, self.target);
        }
    }

    /// The player was put in another place: the traffic around the old one goes. With guests in the world it stays, because
    /// they share it **[ours]**.
    pub fn leave_area(&mut self) {
        if self.guests.is_empty() {
            self.flush_traffic();
        }
    }

    /// Takes every ambient car off the road, the idle ones too, and gives the type timers a new random head start: what a
    /// race start, a restart and a move to another place do. Police, racers and a chase stay.
    pub fn flush_traffic(&mut self) {
        let before = self.cars.len();
        self.cars.retain(|car| !is_ambient(car));
        self.instances.release();
        log::info!("traffic: {} car(s) cleared from the road", before - self.cars.len());
        // Timers that never ran start with their pattern, which also asks for its models (`start_pattern`).
        if !self.timers.started() {
            return;
        }
        if let Some(pattern) = self.patterns.as_ref().and_then(|patterns| patterns.current()) {
            self.timers.reset(&pattern.rules, &mut self.rng.population);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: usize = 20;
    const INTERVAL: f32 = 4.0;

    #[test]
    fn traffic_race_population_a_new_vehicle_waits_for_the_interval_and_an_idle_one_does_not() {
        let mut pool = Instances::default();
        assert!(!pool.take("sedan", 1, 1, LIMIT, INTERVAL));
        pool.advance(4.0);
        assert!(!pool.take("sedan", 1, 1, LIMIT, INTERVAL), "the interval must have passed");
        pool.advance(0.1);
        assert!(pool.take("sedan", 1, 1, LIMIT, INTERVAL));
        assert!(!pool.take("sedan", 1, 2, LIMIT, INTERVAL), "the clock starts again");
        pool.park("Sedan", 1, LIMIT);
        assert!(!pool.take("taxi", 1, 1, LIMIT, INTERVAL), "only a car of the same model is used again");
        assert!(pool.take("sedan", 1, 1, LIMIT, INTERVAL));
        assert_eq!(pool.idle(), 0);
    }

    #[test]
    fn traffic_race_population_a_new_vehicle_gives_up_the_oldest_idle_ones_to_stay_within_the_limit() {
        let mut pool = Instances::default();
        for model in ["truck", "sedan", "taxi"] {
            pool.park(model, slots_of(model), LIMIT);
        }
        pool.advance(5.0);
        // 16 on the road, 4 slots idle: one more needs a slot, and the truck with its trailer goes first.
        assert!(pool.take("van", 1, 16, LIMIT, INTERVAL));
        assert_eq!(pool.idle(), 2);
        assert!(pool.take("sedan", 1, 17, LIMIT, INTERVAL));
        assert!(pool.take("taxi", 1, 18, LIMIT, INTERVAL));
    }

    #[test]
    fn traffic_race_population_the_idle_ones_never_pass_the_limit() {
        let mut pool = Instances::default();
        for _ in 0..50 {
            pool.park("sedan", 1, 3);
        }
        assert_eq!(pool.idle(), 3);
        pool.release();
        assert_eq!(pool.idle(), 0);
    }

    fn slots_of(model: &str) -> usize {
        1 + usize::from(model == "truck")
    }
}

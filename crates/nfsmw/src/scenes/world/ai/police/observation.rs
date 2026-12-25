//! Physical target observations and the pursuit's fractional-rate decision clock.
//! Spec: `police-ai-parity-core.md`, `ai-pursuit-cop-cars.md` section 1.

use glam::Vec3;

use super::super::pursuit::Clock;
use super::{PlayerView, Police};
use crate::scenes::world::StateHasher;

#[cfg(test)]
pub(super) const DECISION_PERIOD: f32 = 4.0 * crate::scenes::world::drive::STEP;

#[derive(Debug)]
pub(super) struct Observation {
    clock: Clock,
    position: Option<Vec3>,
    distance: f32,
    speed: f32,
    jerk: bool,
    nitrous: bool,
    nitrous_input: bool,
    nitrous_boost: f32,
    pub(super) ground_sight_age: Option<f32>,
    pub(super) secondary_seen: bool,
    support_busy: bool,
    speech_phase: Option<blackbox_pursuit::siren::Phase>,
}

impl Default for Observation {
    fn default() -> Self {
        Self {
            clock: Clock::default(),
            position: None,
            distance: 1000.0,
            speed: 0.0,
            jerk: false,
            nitrous: false,
            nitrous_input: false,
            nitrous_boost: 0.0,
            ground_sight_age: None,
            secondary_seen: false,
            support_busy: false,
            speech_phase: None,
        }
    }
}

impl Observation {
    pub(super) fn collect(&mut self, dt: f32, player: &PlayerView) -> Option<f32> {
        self.nitrous = player.nitrous > 0.0;
        self.nitrous_input = player.nos_input;
        self.nitrous_boost = player.nitrous_boost;
        self.clock.advance(dt)
    }

    pub(super) fn observe(&mut self, player: &PlayerView, dt: f32) {
        let previous = self.position.unwrap_or(player.position);
        let blend = 0.1 * dt;
        let lag = previous.lerp(player.position, blend);
        self.position = Some(lag);
        self.distance += (player.position.distance(lag) - self.distance) * blend;
        self.speed += (player.velocity.length() - self.speed) * blend * 0.5;
        let factor = match self.distance > 0.01 {
            true => self.speed * 10.0 / self.distance,
            false => 0.0,
        };
        if factor >= 3.0 {
            self.jerk = true;
        }
        if factor <= 1.75 {
            self.jerk = false;
        }
    }

    pub(super) fn hash_into(&self, hash: &mut StateHasher) {
        self.clock.hash_into(hash);
        hash.bool(self.position.is_some());
        if let Some(position) = self.position {
            hash.vec3(position);
        }
        hash.f32(self.distance);
        hash.f32(self.speed);
        hash.bool(self.jerk);
        hash.bool(self.nitrous);
        hash.bool(self.nitrous_input);
        hash.f32(self.nitrous_boost);
        hash.option_f32(self.ground_sight_age);
        hash.bool(self.secondary_seen);
        hash.bool(self.support_busy);
        hash.bytes(format!("{:?}", self.speech_phase).as_bytes());
    }
}

impl Police {
    pub(in crate::scenes::world::ai) fn set_ground_sight_age(&mut self, age: f32) {
        self.observation.ground_sight_age = Some(age);
    }

    #[cfg(test)]
    pub(in crate::scenes::world::ai) fn observed_ground_age(&self) -> Option<f32> {
        self.observation.ground_sight_age
    }

    pub(in crate::scenes::world::ai) fn set_secondary_visibility(&mut self, seen: bool) {
        self.observation.secondary_seen = seen;
    }
    pub(in crate::scenes::world::ai) fn speech_phase(&self) -> Option<blackbox_pursuit::siren::Phase> {
        self.observation.speech_phase
    }
    pub(in crate::scenes::world::ai) fn set_support_busy(&mut self, busy: bool) {
        self.observation.support_busy = busy;
    }

    pub(super) fn support_busy(&self) -> bool {
        self.observation.support_busy
    }

    pub fn is_jerk(&self) -> bool {
        self.observation.jerk
    }

    pub fn target_nitrous(&self) -> bool {
        self.observation.nitrous
    }

    pub fn target_nitrous_input(&self) -> bool {
        self.observation.nitrous_input
    }
    pub fn target_nitrous_boost(&self) -> f32 {
        self.observation.nitrous_boost
    }

    pub(in crate::scenes::world::ai) fn hash_observation(&self, hash: &mut StateHasher) {
        self.observation.hash_into(hash);
        hash.f32(self.heli_wait);
        hash.u32(self.heli_ticks);
        if let Some(heli) = &self.heli {
            hash.f32(heli.sight.clock().since_seen);
            hash.f32(heli.sight.clock().test_timer);
        }
    }
}

impl super::super::TrafficWorld {
    pub fn note_police_speech(&mut self, phase: Option<blackbox_pursuit::siren::Phase>) {
        use blackbox_pursuit::siren::Phase;
        self.police.set_speech_enabled(phase.is_some());
        self.police.set_speech_setup(phase == Some(Phase::Opening));
        self.police.observation.speech_phase = phase;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::world::drive::STEP;

    fn view(at: Vec3, velocity: Vec3) -> PlayerView {
        PlayerView {
            nos_input: false,
            nitrous_boost: 0.0,
            position: at,
            velocity,
            forward: Vec3::X,
            speed: velocity.length(),
            nitrous: 0.0,
        }
    }

    #[test]
    fn four_positive_ticks_retain_their_scaled_time_across_a_speed_change() {
        let mut observation = Observation::default();
        let player = view(Vec3::ZERO, Vec3::ZERO);
        for scale in [1.0, 0.25, 0.0, 0.25] {
            assert_eq!(observation.collect(STEP * scale, &player), None);
        }
        let elapsed = observation.collect(STEP * 0.5, &player).unwrap();
        assert!((elapsed - 2.0 * STEP).abs() < 1e-7);
        for tick in 1u32..=16 {
            let elapsed = observation.collect(STEP * 0.25, &player);
            assert_eq!(elapsed, tick.is_multiple_of(4).then_some(STEP));
        }
    }

    #[test]
    fn target_smoothing_uses_the_time_of_the_decision() {
        let mut observation = Observation { position: Some(Vec3::ZERO), speed: 30.0, ..Default::default() };
        observation.observe(&view(Vec3::X * 30.0, Vec3::ZERO), STEP);
        assert!((observation.position.unwrap().x - 0.05).abs() < 1e-6);
        assert!((observation.distance - 998.38324).abs() < 1e-4);
        assert!((observation.speed - 29.975).abs() < 1e-5);
    }

    #[test]
    fn circling_triggers_the_jerk_boost_and_straight_travel_clears_it() {
        let mut observation = Observation::default();
        for i in 0..3000 {
            let a = i as f32 * DECISION_PERIOD;
            observation.observe(&view(Vec3::new(a.cos(), a.sin(), 0.0) * 20.0, Vec3::X * 30.0), DECISION_PERIOD);
        }
        assert!(observation.jerk);
        for i in 0..3000 {
            observation.observe(&view(Vec3::X * i as f32 * DECISION_PERIOD * 30.0, Vec3::X * 30.0), DECISION_PERIOD);
        }
        assert!(!observation.jerk);
    }

    #[test]
    fn empty_tank_input_remains_distinct_from_nitrous_engagement() {
        let mut observation = Observation::default();
        let player = PlayerView { nos_input: true, ..view(Vec3::ZERO, Vec3::ZERO) };
        observation.collect(crate::scenes::world::drive::STEP, &player);
        assert!(observation.nitrous_input);
        assert!(!observation.nitrous);
    }
}

//! Active physical collision sounds. See docs/specs/prop-contacts.md.
use super::{CarEvent, ImpactPlayback, ImpactSound, Source};

const SLOTS: usize = 10;
// Compare on the game's world clock, including the last tick of the interval.
const CLOCK_HZ: f64 = 4000.0;
const RECENT: f64 = 0.25;

#[derive(Clone, Copy)]
struct Hit {
    pair: Option<[u64; 2]>,
    intensity: u8,
    priority: u8,
}

impl Hit {
    fn new(sound: &ImpactSound, event: &CarEvent, listener: Option<u64>) -> Self {
        let intensity = (event.magnitude.clamp(0.0, 1.0) * 127.0) as u8;
        let primary = match (event.body_pair, listener) {
            (Some(pair), Some(id)) => pair.contains(&id),
            _ => event.vehicle.is_none() && event.sound_profile == 0,
        };
        let prop = sound.has("SMOKABLE");
        let loud = intensity > 100;
        let major = sound.has("WALL") || sound.has("TWO_CAR");
        let priority = match () {
            _ if sound.has("EVENT") => 10,
            _ if primary && major => 8 + u8::from(loud),
            _ if primary => 7 - u8::from(prop && !loud),
            _ if sound.has("CAR") && major => 5 + u8::from(loud),
            _ if sound.has("CAR") => 4 + u8::from(prop && loud),
            _ => 3 + u8::from(prop && loud && sound.has("WALL")),
        };
        let pair = event.body_pair.filter(|_| prop).map(|[a, b]| [a.min(b), a.max(b)]);
        Self { pair, intensity, priority }
    }

    fn duplicate(self, prior: Self, age: f64) -> bool {
        self.pair.is_some()
            && self.pair == prior.pair
            && (age * CLOCK_HZ).round() <= RECENT * CLOCK_HZ
            && (self.intensity <= 70 || prior.intensity >= 70)
    }
}

enum Admission {
    Free,
    Replace(usize),
    Reject,
}

fn select(hit: Hit, playing: impl Iterator<Item = (usize, Hit, f64)>) -> Admission {
    let mut count = 0;
    let mut lowest = (u8::MAX, 0);
    for (index, other, age) in playing {
        if hit.duplicate(other, age) {
            return Admission::Reject;
        }
        count += 1;
        lowest = lowest.min((other.priority, index));
    }
    if count < SLOTS {
        return Admission::Free;
    }
    if hit.priority > lowest.0 {
        return Admission::Replace(lowest.1);
    }
    Admission::Reject
}

impl ImpactPlayback {
    pub(in crate::audio) fn advance_time(&mut self, dt: f32) {
        for impact in &mut self.active {
            impact.age += f64::from(dt.max(0.0));
        }
    }

    pub(in crate::audio) fn admit(&mut self, sound: &ImpactSound, event: &CarEvent, listener: Option<u64>) -> bool {
        let playing = self.active.iter().enumerate().filter_map(|(i, impact)| {
            let Source::Collision { sound, event, .. } = &impact.source else { return None };
            Some((i, Hit::new(sound, event, listener), impact.age))
        });
        match select(Hit::new(sound, event, listener), playing) {
            Admission::Free => true,
            Admission::Reject => false,
            Admission::Replace(index) => {
                self.active.remove(index);
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    fn hit(pair: [u64; 2], intensity: u8) -> Hit {
        let mut event = CarEvent::test_hit(Vec3::ZERO, f32::from(intensity) / 127.0);
        event.body_pair = Some(pair);
        let sound = ImpactSound { description: vec!["SMOKABLE".into(), "CAR".into()], ..Default::default() };
        Hit::new(&sound, &event, Some(12))
    }

    #[test]
    fn both_callbacks_share_one_recent_impact_but_a_row_of_props_is_distinct() {
        let prior = hit([12, 4], 70);
        assert!(hit([4, 12], 127).duplicate(prior, 0.25));
        assert!(!hit([4, 12], 70).duplicate(prior, 0.25025));
        assert!(!hit([12, 5], 70).duplicate(prior, 0.01));
        assert!(!hit([13, 4], 70).duplicate(prior, 0.01));
        assert!(hit([12, 4], 70).duplicate(hit([4, 12], 69), 0.01));
        assert!(!hit([12, 4], 71).duplicate(hit([4, 12], 69), 0.01));
    }

    #[test]
    fn a_quarter_second_is_inclusive_even_after_fifteen_fixed_steps() {
        let age = 15.0 * f64::from(1.0_f32 / 60.0);
        let same = hit([12, 4], 127);
        assert!(same.duplicate(same, age));
        assert!(!same.duplicate(same, age + 1.0 / 4000.0));
    }

    #[test]
    fn a_full_bank_keeps_equal_hits_and_gives_way_to_a_stronger_one() {
        let active = || (0..10).map(|i| (i, hit([12, 100 + i as u64], 100), 0.01));
        assert!(matches!(select(hit([12, 20], 100), active()), Admission::Reject));
        assert!(matches!(select(hit([12, 20], 101), active()), Admission::Replace(0)));
        assert!(matches!(select(hit([12, 20], 100), active().take(9)), Admission::Free));
        assert!(matches!(select(hit([101, 12], 127), active()), Admission::Reject));
    }
}

//! What makes one street-race flame differ from the next: how hard and how long the nitrous burns, the speed, what is
//! left in the bottle and chance. The sliders stay the middle of it.
use super::burst::random;

/// Seconds after which a held burn is most of the way to its full size.
const BUILD_SECONDS: f32 = 0.9;
/// Seconds in which the first burst, larger than the flame after it, dies down.
const KICK_SECONDS: f32 = 0.22;
/// The part of the bottle below which the flame starts to starve.
const LOW: f32 = 0.22;

/// What the flame reacts to at one moment.
#[derive(Clone, Copy, Debug)]
pub(super) struct Moment {
    /// Seconds since ignition.
    pub held: f32,
    /// How hard the engine works, 0 to 1.
    pub load: f32,
    /// Metres per second.
    pub speed: f32,
    /// What is left in the bottle, 0 to 1.
    pub bottle: f32,
    /// Changes with every ignition.
    pub seed: f32,
}

/// Factors on the settings of the flame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Factors {
    pub length: f32,
    pub width: f32,
    pub brightness: f32,
    pub core: f32,
    pub sputter: f32,
    pub rise: f32,
    pub wind: f32,
    pub blast: f32,
}

impl Factors {
    const STEADY: Self =
        Self { length: 1.0, width: 1.0, brightness: 1.0, core: 1.0, sputter: 1.0, rise: 1.0, wind: 1.0, blast: 1.0 };
}

impl Moment {
    /// `amount` 0 leaves every setting as it is, 1 is the usual variation.
    pub fn factors(self, amount: f32) -> Factors {
        if amount <= 0.0 {
            return Factors::STEADY;
        }
        // From -1 to 1, a character of its own for every ignition.
        let chance = |salt: u32| 2.0 * random((self.seed * 65536.0) as u32 ^ salt.wrapping_mul(0x9e37_79b9)) - 1.0;
        // Long swells, slow enough to see as such between the quick bursts of the gas.
        let phase = self.seed * 2.4;
        let swell = 0.6 * (self.held * 5.3 + phase).sin() + 0.4 * (self.held * 8.9 - phase * 1.7).sin();
        let built = 1.0 - (-self.held / BUILD_SECONDS).exp();
        let push = built * self.load.clamp(0.0, 1.0);
        let kick = (0.8 + 0.4 * chance(6)) * (-self.held / KICK_SECONDS).exp();
        // -1 when parked, 0 around 100 km/h, towards 1 at full speed.
        let fast = 2.0 * self.speed / (self.speed + 28.0) - 1.0;
        let starved = 1.0 - (self.bottle / LOW).clamp(0.0, 1.0);
        let vary = |by: f32, low: f32, high: f32| (1.0 + amount * by).clamp(low, high);
        Factors {
            length: vary(
                0.42 * (push - 0.68) + 0.55 * kick + 0.16 * fast + 0.12 * swell + 0.08 * chance(1) - 0.30 * starved,
                0.4,
                1.9,
            ),
            width: vary(
                0.26 * (push - 0.62) + 0.42 * kick - 0.16 * fast + 0.10 * swell + 0.12 * chance(2) - 0.15 * starved,
                0.5,
                1.7,
            ),
            brightness: vary(0.20 * (push - 0.55) + 0.20 * kick + 0.14 * swell - 0.25 * starved, 0.4, 1.5),
            core: vary(0.50 * (push - 0.55) + 0.30 * kick - 0.40 * starved, 0.0, 1.8),
            sputter: vary(0.22 * chance(3) - 0.25 * (push - 0.55) + 0.90 * starved, 0.3, 2.2),
            rise: vary(-0.55 * fast + 0.20 * chance(4), 0.0, 2.2),
            wind: vary(0.45 * fast, 0.3, 1.9),
            blast: vary(0.55 + 0.45 * chance(5), 0.6, 3.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRIVING: Moment = Moment { held: 1.5, load: 1.0, speed: 50.0, bottle: 0.8, seed: 3.1 };

    #[test]
    fn at_zero_nothing_changes_and_the_settings_stay_the_middle() {
        assert_eq!(Moment { bottle: 0.0, ..DRIVING }.factors(0.0), Factors::STEADY);
        for amount in [1.0, 2.0] {
            let count = 400;
            let mean = |field: fn(&Factors) -> f32| {
                let all = (0..count).map(|i| {
                    let part = i as f32 / count as f32;
                    let seed = (part * 37.0) % 19.0;
                    Moment { held: 2.5 * part, speed: 15.0 + 60.0 * part, seed, ..DRIVING }.factors(amount)
                });
                all.map(|f| field(&f)).sum::<f32>() / count as f32
            };
            for value in [mean(|f| f.length), mean(|f| f.width), mean(|f| f.brightness)] {
                assert!((0.85..1.2).contains(&value), "{value} at {amount}");
            }
        }
    }

    #[test]
    fn it_bursts_then_grows_while_held_stretches_with_speed_and_starves_at_the_end_of_the_bottle() {
        let mean = |moment: Moment, field: fn(&Factors) -> f32| {
            (0..200).map(|i| field(&Moment { seed: i as f32 * 0.09, ..moment }.factors(1.0))).sum::<f32>() / 200.0
        };
        let (length, width) = (|f: &Factors| f.length, |f: &Factors| f.width);
        let settling = Moment { held: 0.5, ..DRIVING };
        assert!(mean(DRIVING, length) > mean(settling, length) + 0.08);
        assert!(mean(Moment { held: 0.02, ..DRIVING }, width) > mean(settling, width) + 0.1);
        assert!(mean(DRIVING, length) > mean(Moment { load: 0.2, ..DRIVING }, length) + 0.2);
        let slow = Moment { speed: 5.0, ..DRIVING };
        assert!(mean(DRIVING, length) > mean(slow, length) && mean(DRIVING, width) < mean(slow, width));
        assert!(
            mean(DRIVING, |f| f.rise) < mean(slow, |f| f.rise) && mean(DRIVING, |f| f.wind) > mean(slow, |f| f.wind)
        );
        let empty = Moment { bottle: 0.02, ..DRIVING };
        assert!(mean(empty, |f| f.sputter) > mean(DRIVING, |f| f.sputter) + 0.5);
        assert!(mean(empty, length) < mean(DRIVING, length));
    }

    #[test]
    fn it_never_jumps_from_one_picture_to_the_next() {
        let mut last = Moment { held: 0.0, ..DRIVING }.factors(2.0);
        for step in 1..600 {
            let next = Moment { held: step as f32 / 120.0, bottle: 1.0 - step as f32 / 600.0, ..DRIVING }.factors(2.0);
            assert!((next.length - last.length).abs() < 0.05 && (next.width - last.width).abs() < 0.05);
            last = next;
        }
    }
}

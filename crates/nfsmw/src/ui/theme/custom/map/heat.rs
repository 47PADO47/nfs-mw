//! The heat on the ring as it is drawn: it follows the car's heat with a little weight, runs full before the next level
//! begins, and says when that was. The level and the ring go together, a moment after the heat itself.

use super::super::cluster::Spring;
use super::super::tokens::Motion;

/// How long the ring takes to settle, seconds, and how close it is there.
const SETTLE_S: f32 = 0.45;
const THERE: f32 = 0.004;
/// A change larger than this is another car, not a chase.
const ANOTHER: f32 = 1.5;
/// How long the light of a new level takes, seconds.
const RISE_S: f32 = 0.70;

/// The ring's state between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeatRing {
    frame: Option<f32>,
    heat: Spring,
    rose: Option<f32>,
}

/// The heat as the ring shows it on one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub level: u32,
    /// How far it is to the next level, 0 to 1.
    pub next: f32,
    /// The level has just risen.
    pub rise: Option<Rise>,
}

/// How far the light of a new level is, 0 to 1, and whether it moves or is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rise {
    pub t: f32,
    pub moves: bool,
}

impl HeatRing {
    /// The ring on the frame at `now`, `dt` seconds after the last, for a car with `heat` (its level and how far it is to the
    /// next). The same frame twice moves nothing.
    pub fn step(&mut self, heat: Option<(u32, f32)>, (now, dt): (f32, f32), motion: &Motion) -> Option<Shown> {
        let Some((level, next)) = heat else {
            *self = Self::default();
            return None;
        };
        let target = level as f32 + next;
        if self.frame != Some(now) {
            self.frame = Some(now);
            self.advance(target, now, dt, motion);
        }
        let shown = self.heat.value().unwrap_or(target);
        let age = self.rose.map(|rose| now - rose).filter(|age| (0.0..RISE_S).contains(age));
        Some(Shown {
            level: shown as u32,
            next: shown.fract(),
            rise: age.map(|age| Rise { t: age / RISE_S, moves: motion.pulse_moves }),
        })
    }

    fn advance(&mut self, target: f32, now: f32, dt: f32, motion: &Motion) {
        let Some(before) = self.heat.value() else {
            self.heat.step(target, 0.0, 0.0);
            return;
        };
        // Heat that is taken away, by a new look or a garage, is simply gone.
        let another = (target - before).abs() > ANOTHER || target < before;
        let after = match motion.pulse_moves && !another {
            true => self.heat.step(target, dt, SETTLE_S),
            false => self.heat.step(target, dt.max(f32::MIN_POSITIVE), 0.0),
        };
        let after = match (after - target).abs() < THERE {
            true => self.heat.step(target, 1.0, 0.0),
            false => after,
        };
        if !another && after.floor() > before.floor() {
            self.rose = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn run(ring: &mut HeatRing, heat: (u32, f32), from: f32, frames: u32) -> Shown {
        let step = |i| ring.step(Some(heat), (from + i as f32 * DT, DT), &Motion::FULL).unwrap();
        (0..frames).map(step).last().unwrap()
    }

    #[test]
    fn the_ring_runs_full_before_the_level_rises_and_the_rise_is_soon_over() {
        let mut ring = HeatRing::default();
        assert_eq!(
            run(&mut ring, (1, 0.75), 0.0, 5),
            Shown { level: 1, next: 0.75, rise: None },
            "nothing at the start"
        );
        let lagging = run(&mut ring, (2, 0.0), 1.0, 3);
        assert!(lagging.level == 1 && lagging.next > 0.75 && lagging.rise.is_none(), "{lagging:?}");
        let risen = run(&mut ring, (2, 0.0), 2.0, 40);
        assert!(risen.level == 2 && risen.next < 0.01 && risen.rise.is_some(), "{risen:?}");
        assert_eq!(run(&mut ring, (2, 0.0), 4.0, 60), Shown { level: 2, next: 0.0, rise: None });
    }

    #[test]
    fn heat_that_goes_or_another_cars_is_shown_at_once() {
        let mut ring = HeatRing::default();
        run(&mut ring, (4, 0.5), 0.0, 2);
        assert_eq!(run(&mut ring, (1, 0.0), 1.0, 1), Shown { level: 1, next: 0.0, rise: None });
        assert_eq!(run(&mut ring, (5, 0.25), 2.0, 1), Shown { level: 5, next: 0.25, rise: None });
        assert_eq!(ring.step(None, (3.0, DT), &Motion::FULL), None);
    }
}

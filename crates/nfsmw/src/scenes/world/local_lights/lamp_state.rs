//! What makes one street lamp differ from the next: the kind of bulb, its age, and now and then a fault. All of it stays
//! with the place of the lamp. Enhancement; the installed game says nothing about it.
use super::city::Style;
use super::street_fronts::chance;
use glam::{Vec2, Vec3};

/// Old sodium bulbs, and the plain white of a main road.
const SODIUM: Vec3 = Vec3::new(1.44, 0.80, 0.34);
const WHITE: Vec3 = Vec3::new(1.02, 1.03, 1.10);
/// The old quarter around the campus, where even the tall lamps are sodium: its middle and reach.
const OLD_QUARTER: (Vec2, f32) = (Vec2::new(650.0, 2450.0), 900.0);
/// How large a stretch of streets shares one kind of bulb, in metres.
const DISTRICT: f32 = 420.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::scenes::world) struct LampState {
    pub colour: Vec3,
    pub level: f32,
}

/// A smooth number from 0 to 1 over the map.
fn district(at: Vec3) -> f32 {
    let p = at.truncate() / DISTRICT;
    let (cell, t) = (p.floor(), p - p.floor());
    let t = t * t * (3.0 - 2.0 * t);
    let corner = |x: f32, y: f32| chance((cell + Vec2::new(x, y)).extend(9.0));
    let low = corner(0.0, 0.0) * (1.0 - t.x) + corner(1.0, 0.0) * t.x;
    let high = corner(0.0, 1.0) * (1.0 - t.x) + corner(1.0, 1.0) * t.x;
    let quarter = (-((at.truncate() - OLD_QUARTER.0) / OLD_QUARTER.1).length_squared()).exp();
    low * (1.0 - t.y) + high * t.y + 0.7 * quarter
}

/// A bulb that is about to fail: steady for seconds, then a short burst of drops.
fn flicker(clock: f32, phase: f32) -> f32 {
    let period = 5.0 + 6.0 * phase;
    let t = (clock + 40.0 * phase).rem_euclid(period);
    if t > 0.9 {
        return 0.78;
    }
    0.12 + 0.66 * chance(Vec3::new((t * 13.0).floor(), phase * 512.0, (clock / period).floor()))
}

impl LampState {
    /// The lamp of `style` at `at`, whose own colour is `colour`. `main` is 1 for the big lamps of a main road and 0 for
    /// the small ones of a side street.
    pub(super) fn of(style: Style, colour: Vec3, main: f32, at: Vec3, clock: f32) -> Self {
        if !style.optics() {
            return Self { colour, level: 1.0 };
        }
        let chance = chance(at);
        // One in twenty got another bulb than its neighbours.
        let old = if (0.40..0.45).contains(&chance) { 0.1 } else { district(at) };
        let old = ((old - 0.25) * 2.0).clamp(0.0, 1.0);
        let side = colour.lerp(SODIUM, 0.35 + 0.55 * old);
        let tall = colour.lerp(WHITE, 0.6).lerp(SODIUM, 0.85 * ((old - 0.45) / 0.4).clamp(0.0, 1.0));
        let colour = side.lerp(tall, main);
        let level = match chance {
            c if c < 0.02 => flicker(clock, chance * 50.0),
            c if c < 0.08 => 0.35 + 4.0 * (c - 0.02),
            c => 0.84 + 0.28 * c,
        };
        Self { colour, level }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn street(count: u32) -> impl Iterator<Item = Vec3> {
        (0..count).map(|i| Vec3::new(i as f32 * 27.0 - 4000.0, (i % 40) as f32 * 90.0, 106.0))
    }

    #[test]
    fn a_few_lamps_are_weak_or_flicker_and_the_rest_are_steady() {
        let level = |at, clock| LampState::of(Style::Road, Vec3::ONE, 0.0, at, clock).level;
        let weak = street(2000).filter(|&at| level(at, 0.0) < 0.65).count();
        let faulty = street(2000).filter(|&at| (0..200).any(|t| level(at, t as f32 * 0.1) != level(at, 0.0))).count();
        assert!((60..240).contains(&weak), "{weak}");
        assert!((15..90).contains(&faulty), "{faulty}");
        assert!(street(2000).all(|at| (0.1..1.15).contains(&level(at, 3.0))));
    }

    #[test]
    fn side_streets_are_warmer_than_main_roads() {
        for at in street(400).filter(|&at| district(at) < 0.4) {
            let side = LampState::of(Style::Road, Vec3::new(1.28, 0.92, 0.62), 0.0, at, 0.0).colour;
            let main = LampState::of(Style::Road, Vec3::new(0.79, 1.05, 1.49), 1.0, at, 0.0).colour;
            assert!(side.x / side.z > 1.5 * main.x / main.z, "{side} {main}");
        }
        let sign = LampState::of(Style::Amber, Vec3::X, 0.0, Vec3::ONE, 0.0);
        assert_eq!(sign, LampState { colour: Vec3::X, level: 1.0 }, "warning lights keep their colour");
    }
}

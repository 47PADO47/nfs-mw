//! Where the rain is that the renderer draws drop by drop (`docs/rain.md`). Drops only fall and drift with the wind: nothing
//! here moves them along with the camera or the car.
use blackbox_gfx::{RAIN_GROUPS, Rainfall};
use glam::{DVec3, Vec3};

/// How fast the smallest and the largest drops fall, metres a second.
const FALLS: [f32; 2] = [7.5, 11.0];
/// How much faster the heaviest rain comes down, in its own draught.
const DRAUGHT: f32 = 0.2;
/// How far the wind slants the rain, metres aside for each metre down, per metre a second of wind. Every drop shares the
/// slant, however fast it falls. A storm makes about 9 degrees of it: more reads as streaks that come from one point.
const SLANT: f32 = 0.017;
/// How far the slants of single drops differ.
const STRAY: f32 = 0.015;
/// The most a fast car slants the streaks towards itself, metres aside for each metre down: about 10 degrees.
const LEAN: f32 = 0.18;
/// Speeds at which that starts and at which it is complete, metres a second.
const LEAN_FROM: [f32; 2] = [8.0, 60.0];
/// Seconds over which it follows the car.
const EASE: f32 = 0.9;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Downpour {
    moved: [DVec3; RAIN_GROUPS],
    velocities: [Vec3; RAIN_GROUPS],
    gusts: DVec3,
    /// How the car slants the streaks, level.
    lean: Vec3,
    speed: f32,
    seconds: f64,
}

impl Downpour {
    /// `car` is the car's velocity. The camera has no say in it: a look around or a shake would otherwise turn the rain.
    pub fn update(&mut self, dt: f32, car: Vec3, amount: f32, wind: Vec3) {
        self.seconds += f64::from(dt);
        self.gusts += (wind * dt).as_dvec3();
        for (group, (velocity, moved)) in self.velocities.iter_mut().zip(&mut self.moved).enumerate() {
            let size = group as f32 / (RAIN_GROUPS - 1) as f32;
            let fall = (FALLS[0] + (FALLS[1] - FALLS[0]) * size) * (1.0 + DRAUGHT * amount);
            let (sin, cos) = (group as f32 * 2.4).sin_cos();
            *velocity = (wind * SLANT + Vec3::new(cos * STRAY, sin * STRAY, -1.0)) * fall;
            *moved += (*velocity * dt).as_dvec3();
        }
        let level = car.with_z(0.0);
        let fast = ((level.length() - LEAN_FROM[0]) / (LEAN_FROM[1] - LEAN_FROM[0])).clamp(0.0, 1.0);
        let follow = 1.0 - (-dt / EASE).exp();
        self.lean = self.lean.lerp(-level.normalize_or_zero() * LEAN * fast, follow);
        self.speed += (level.length() - self.speed) * follow;
    }

    /// The rain of this frame, in `light`.
    pub fn rainfall(&self, amount: f32, [light, haze]: [Vec3; 2], night: f32, ground: f32) -> Rainfall {
        Rainfall {
            amount,
            moved: self.moved,
            streaks: self.velocities.map(|velocity| velocity - self.lean * velocity.z),
            speed: self.speed,
            gusts: self.gusts,
            seconds: self.seconds,
            light,
            haze,
            night,
            ground,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK: f32 = 1.0 / 60.0;
    const WIND: Vec3 = Vec3::new(8.0, 5.0, 0.0);

    /// Degrees between each streak and the plumb line.
    fn slants(rain: &Downpour) -> [f32; RAIN_GROUPS] {
        let fall = rain.rainfall(1.0, [Vec3::ONE; 2], 0.0, 0.0);
        fall.streaks.map(|streak| streak.angle_between(Vec3::NEG_Z).to_degrees())
    }

    #[test]
    fn a_drop_falls_past_a_fast_turning_car_as_past_a_parked_one() {
        let (mut parked, mut driven) = (Downpour::default(), Downpour::default());
        for step in 0..180 {
            let (sin, cos) = (step as f32 * 0.02).sin_cos();
            parked.update(TICK, Vec3::ZERO, 1.0, WIND);
            driven.update(TICK, Vec3::new(cos, sin, 0.0) * 55.0, 1.0, WIND);
        }
        assert_eq!((parked.moved, parked.velocities), (driven.moved, driven.velocities));
        let fallen = driven.moved.map(|moved| moved.z / 3.0);
        assert!(fallen.iter().all(|fall| (-13.5..-7.0).contains(fall)), "{fallen:?}");
    }

    #[test]
    fn streaks_stay_steep_at_any_speed_and_never_jump() {
        let mut rain = Downpour::default();
        rain.update(TICK, Vec3::ZERO, 1.0, WIND);
        assert!(slants(&rain).iter().all(|slant| *slant < 11.0), "{:?}", slants(&rain));
        for step in 0..600 {
            let before = slants(&rain);
            // Full speed, a crash and back.
            let speed = if (200..300).contains(&step) { 0.0 } else { 90.0 };
            rain.update(TICK, Vec3::NEG_X * speed, 1.0, WIND);
            let now = slants(&rain);
            assert!(now.iter().zip(before).all(|(now, before)| *now < 22.0 && (now - before).abs() < 0.5), "{now:?}");
        }
    }

    #[test]
    fn streaks_are_as_long_at_full_speed_as_at_rest() {
        let (mut parked, mut driven) = (Downpour::default(), Downpour::default());
        for _ in 0..300 {
            parked.update(TICK, Vec3::ZERO, 1.0, Vec3::ZERO);
            driven.update(TICK, Vec3::Y * 90.0, 1.0, Vec3::ZERO);
        }
        let long = |rain: &Downpour| rain.rainfall(1.0, [Vec3::ONE; 2], 0.0, 0.0).streaks.map(Vec3::length);
        assert!(long(&driven).iter().zip(long(&parked)).all(|(driven, parked)| *driven < parked * 1.05));
    }
}

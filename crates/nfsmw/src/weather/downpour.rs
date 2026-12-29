//! Where the rain is that the renderer draws drop by drop (`docs/rain.md`). Drops only fall and drift with the wind: nothing
//! here moves them along with the camera or the car.
use blackbox_gfx::{RAIN_GROUPS, Rainfall};
use glam::{DVec3, Vec3};

/// Millimetres an hour in the hardest rain. Less of it goes with the square of the amount: 4.5 in light rain (0.3).
const HARDEST: f32 = 50.0;
/// The finest drop that is seen on its own, millimetres. Finer ones are most of the rain and make up its veils.
const SEEN: f32 = 2.0;
/// How fast the air itself comes down in the hardest rain, metres a second.
const DRAUGHT: f32 = 2.5;
/// How much of the wind over the city there is between its houses.
const SHELTERED: f32 = 0.8;
/// How far the eddies push single drops aside: metres a second, and more by this share of the wind.
const STRAY: [f32; 2] = [0.2, 0.08];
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
    sizes: [f32; RAIN_GROUPS],
    gusts: DVec3,
    /// How the car slants the streaks, level.
    lean: Vec3,
    speed: f32,
    seconds: f64,
}

/// The diameter of the drops of `group` in rain of `amount`, millimetres. Marshall and Palmer: harder rain has larger drops.
fn diameter(group: usize, amount: f32) -> f32 {
    let rate = (HARDEST * amount * amount).max(0.1);
    let steep = 4.1 * rate.powf(-0.21);
    let smaller = (group as f32 + 0.5) / RAIN_GROUPS as f32;
    SEEN - (1.0 - smaller).ln() / steep
}

/// How fast a drop of `diameter` millimetres falls in still air, metres a second (Atlas and others, after Gunn and Kinzer).
fn terminal(diameter: f32) -> f32 {
    9.65 - 10.3 * (-0.6 * diameter).exp()
}

impl Downpour {
    /// `car` is the car's velocity. The camera has no say in it: a look around or a shake would otherwise turn the rain.
    pub fn update(&mut self, dt: f32, car: Vec3, amount: f32, wind: Vec3) {
        self.seconds += f64::from(dt);
        self.gusts += (wind * dt).as_dvec3();
        // A drop goes along with the air around it, so a slow one slants more.
        let air = (wind * SHELTERED).with_z(-DRAUGHT * amount * amount);
        let stray = STRAY[0] + STRAY[1] * wind.length();
        for (group, (velocity, moved)) in self.velocities.iter_mut().zip(&mut self.moved).enumerate() {
            let size = diameter(group, amount);
            let (sin, cos) = (group as f32 * 2.4).sin_cos();
            *velocity = air + Vec3::new(cos * stray, sin * stray, -terminal(size));
            *moved += (*velocity * dt).as_dvec3();
            self.sizes[group] = size * 0.001;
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
            sizes: self.sizes,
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
    const WIND: Vec3 = Vec3::new(6.0, 3.2, 0.0);

    fn fall(rain: &Downpour) -> Rainfall {
        rain.rainfall(1.0, [Vec3::ONE; 2], 0.0, 0.0)
    }

    /// Degrees between each streak and the plumb line.
    fn slants(rain: &Downpour) -> [f32; RAIN_GROUPS] {
        fall(rain).streaks.map(|streak| streak.angle_between(Vec3::NEG_Z).to_degrees())
    }

    #[test]
    fn drops_fall_as_measured_and_harder_rain_has_larger_ones() {
        // Gunn and Kinzer, 1949: millimetres and metres a second.
        for (size, speed) in [(1.0, 4.03), (2.0, 6.49), (3.0, 8.06), (4.0, 8.83), (5.0, 9.09)] {
            assert!((terminal(size) - speed).abs() < 0.2, "{size} mm falls at {}", terminal(size));
        }
        for group in 0..RAIN_GROUPS {
            let sizes = [0.0, 0.3, 0.7, 1.0].map(|amount| diameter(group, amount));
            assert!(sizes.is_sorted() && sizes[0] >= SEEN && sizes[3] < 4.0, "{sizes:?}");
        }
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
    }

    #[test]
    fn a_streak_beside_a_parked_car_lies_along_the_path_of_its_drop() {
        let mut rain = Downpour::default();
        rain.update(TICK, Vec3::ZERO, 0.3, WIND);
        let before = rain.moved;
        rain.update(TICK, Vec3::ZERO, 0.3, WIND);
        for ((now, before), streak) in rain.moved.iter().zip(before).zip(fall(&rain).streaks) {
            assert!((*now - before).as_vec3().angle_between(streak) < 0.001);
        }
    }

    #[test]
    fn light_rain_slants_a_little_a_storm_more_and_all_of_it_downwind() {
        let mean = |amount: f32| {
            let (mut breeze, mut rain) = (super::super::breeze::Breeze::default(), Downpour::default());
            let mut sum = 0.0;
            for _ in 0..60 * 60 {
                breeze.step(TICK, amount);
                rain.update(TICK, Vec3::ZERO, amount, breeze.velocity());
                sum += slants(&rain).iter().sum::<f32>() / RAIN_GROUPS as f32;
                let aside = breeze.velocity().normalize();
                assert!(fall(&rain).streaks.iter().all(|streak| streak.dot(aside) > 0.0));
            }
            sum / 3600.0
        };
        let (light, storm) = (mean(0.3), mean(1.0));
        assert!((8.0..15.0).contains(&light) && (22.0..34.0).contains(&storm), "{light} {storm}");
    }

    #[test]
    fn driving_slants_streaks_by_a_bounded_amount_and_never_jumps() {
        let mut rain = Downpour::default();
        for step in 0..600 {
            let before = slants(&rain);
            // Full speed, a crash and back.
            let speed = if (200..300).contains(&step) { 0.0 } else { 90.0 };
            rain.update(TICK, Vec3::NEG_X * speed, 1.0, Vec3::ZERO);
            let now = slants(&rain);
            let steady = step == 0 || now.iter().zip(before).all(|(now, before)| (now - before).abs() < 0.5);
            assert!(steady && now.iter().all(|now| *now < 13.0), "{now:?}");
        }
    }

    #[test]
    fn streaks_are_as_long_at_full_speed_as_at_rest() {
        let (mut parked, mut driven) = (Downpour::default(), Downpour::default());
        for _ in 0..300 {
            parked.update(TICK, Vec3::ZERO, 1.0, Vec3::ZERO);
            driven.update(TICK, Vec3::Y * 90.0, 1.0, Vec3::ZERO);
        }
        let long = |rain: &Downpour| fall(rain).streaks.map(Vec3::length);
        assert!(long(&driven).iter().zip(long(&parked)).all(|(driven, parked)| *driven < parked * 1.05));
    }
}

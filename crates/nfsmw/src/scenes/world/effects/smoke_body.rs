//! What the smoke knows of the cars and the light around it (docs/specs/smoke-behaviour.md): a box per car that keeps
//! puffs out of the cabin, and the light a puff is seen in.

use glam::{Quat, Vec3};

use super::super::local_lights::StreetGlow;
use super::super::{drive::CarPose, space};
use super::rain::lamp_light;

/// The share of its day colour smoke keeps at night away from lamps: grey-blue, a little lighter than the road so it
/// stays visible, far below white. A modelling choice.
const NIGHT: Vec3 = Vec3::new(0.50, 0.57, 0.70);
/// How much of its radius a puff keeps between its middle and the bodywork.
const CLEARANCE: f32 = 0.75;
/// The fastest a car pushes a puff aside, metres a second.
const PUSH_SPEED: f32 = 3.0;

/// The box of one car, in its own space: x forward, y left, z up.
#[derive(Clone, Copy, Debug)]
pub(in crate::scenes::world) struct SmokeBody {
    centre: Vec3,
    rotation: Quat,
    half: Vec3,
}

impl SmokeBody {
    /// `half` and `pivot` are the car's body box in physics axes. `None` for a box or pose that cannot be used.
    pub fn new(pose: &CarPose, half: Vec3, pivot: Vec3) -> Option<Self> {
        let usable = pose.position.is_finite() && pose.rotation.is_normalized() && pivot.is_finite();
        if !usable || !half.is_finite() || half.min_element() <= 0.0 {
            return None;
        }
        let centre = pose.position + pose.rotation * space::to_render(pivot.to_array());
        Some(Self { centre, rotation: pose.rotation, half: Vec3::new(half.z, half.x, half.y) })
    }

    fn local(&self, point: Vec3) -> Vec3 {
        self.rotation.inverse() * (point - self.centre)
    }

    fn near(&self, point: Vec3, reach: f32) -> bool {
        self.centre.distance_squared(point) < (self.half.length() + reach).powi(2)
    }

    /// Moves a puff of `radius` towards the nearest side or end of the car, never up through it. Returns how much of
    /// the puff may show: 0 for one that would hang in the cabin. `lean` picks the side of a puff in the middle.
    pub fn push(&self, point: &mut Vec3, radius: f32, lean: f32, dt: f32) -> f32 {
        let gap = radius * CLEARANCE;
        if !self.near(*point, gap) {
            return 1.0;
        }
        let at = self.local(*point);
        let depth = self.half + Vec3::splat(gap) - at.abs();
        if depth.min_element() <= 0.0 {
            return 1.0;
        }
        // What already floats above the roof stays above it.
        if at.z > self.half.z {
            *point += self.rotation * Vec3::Z * depth.z.min(PUSH_SPEED * dt);
            return 1.0 - (depth.z / gap).clamp(0.0, 1.0);
        }
        let side = if at.y.abs() > 0.05 { at.y.signum() } else { lean.signum() };
        let way = match depth.y <= depth.x {
            true => Vec3::Y * side,
            false => Vec3::X * at.x.signum(),
        };
        let out = depth.x.min(depth.y);
        *point += self.rotation * way * out.min(PUSH_SPEED * dt);
        // Below the windows the bodywork itself hides what is inside, and the arch of the tyre may smoke.
        let glass = ((at.z + gap) / 0.3).clamp(0.0, 1.0);
        1.0 - glass * (out / gap).clamp(0.0, 1.0)
    }

    /// The light of the car's own lamps on a puff at night: red behind it, warm white ahead.
    fn lamps(&self, point: Vec3) -> Vec3 {
        if !self.near(point, 6.0) {
            return Vec3::ZERO;
        }
        let at = self.local(point);
        let lamp = Vec3::new(self.half.x, self.half.y * 0.7, 0.0);
        let away = Vec3::new(at.x.abs(), at.y.abs(), at.z) - lamp;
        let beyond = (away.x / 0.4).clamp(0.0, 1.0);
        let (tint, reach) = match at.x < 0.0 {
            true => (Vec3::new(0.34, 0.035, 0.02), 2.2),
            false => (Vec3::new(0.45, 0.43, 0.39), 6.0),
        };
        tint * (beyond * (1.0 - away.length() / reach).max(0.0).powi(2))
    }
}

/// The light puffs are seen in: 1 leaves a colour as it is by day.
pub(in crate::scenes::world) struct SmokeLight<'a> {
    /// 0 by day, 1 at night.
    pub night: f32,
    pub lamps: &'a [StreetGlow],
}

impl SmokeLight<'_> {
    pub fn at(&self, point: Vec3, bodies: &[SmokeBody]) -> Vec3 {
        if self.night <= 0.0 {
            return Vec3::ONE;
        }
        let cars: Vec3 = bodies.iter().map(|body| body.lamps(point)).sum();
        let lit = lamp_light(point, self.lamps) * 0.4 + cars;
        (Vec3::ONE.lerp(NIGHT, self.night) + lit * self.night).min(Vec3::ONE)
    }
}

/// Smoke as it is by day, for tests that only count or place puffs.
#[cfg(test)]
pub(in crate::scenes::world) const DAYLIGHT: SmokeLight<'static> = SmokeLight { night: 0.0, lamps: &[] };

#[cfg(test)]
mod tests {
    use super::*;

    const NIGHT_SKY: SmokeLight<'static> = SmokeLight { night: 1.0, lamps: &[] };

    fn car() -> SmokeBody {
        let pose =
            CarPose { position: Vec3::ZERO, rotation: Quat::from_rotation_z(0.7), wheels: [Default::default(); 4] };
        SmokeBody::new(&pose, Vec3::new(0.9, 0.55, 2.2), Vec3::Y * 0.7).unwrap()
    }

    #[test]
    fn a_puff_leaves_the_cabin_by_a_side_or_an_end_and_never_shows_inside() {
        let body = car();
        for start in [Vec3::new(-1.0, 0.0, 0.2), Vec3::new(0.5, -0.4, 0.3), Vec3::new(-2.0, 0.1, 0.1)] {
            let mut point = body.centre + body.rotation * start;
            assert!(body.push(&mut point, 0.8, 1.0, 1.0 / 60.0) < 0.05, "nothing hangs in the cabin at {start}");
            for _ in 0..120 {
                body.push(&mut point, 0.8, 1.0, 1.0 / 60.0);
            }
            let end = body.local(point);
            assert!((end.z - start.z).abs() < 1e-4, "not lifted through the roof");
            assert!(end.y.abs() > 1.4 || end.x.abs() > 2.7, "outside the car: {end}");
            assert!(body.push(&mut point, 0.8, 1.0, 1.0 / 60.0) > 0.99);
        }
    }

    #[test]
    fn a_young_puff_in_the_wheel_arch_shows_and_a_distant_one_is_left_alone() {
        let body = car();
        let mut arch = body.centre + body.rotation * Vec3::new(-1.35, 0.8, -0.55);
        assert_eq!(body.push(&mut arch, 0.25, 1.0, 1.0 / 60.0), 1.0);
        let far = Vec3::new(9.0, 9.0, 0.5);
        let mut moved = far;
        assert_eq!(body.push(&mut moved, 1.0, 1.0, 1.0 / 60.0), 1.0);
        assert_eq!(moved, far);
    }

    #[test]
    fn day_keeps_the_colour_and_night_is_dark_except_by_the_lamps() {
        let body = car();
        let behind = body.centre + body.rotation * Vec3::new(-2.8, 0.6, 0.0);
        assert_eq!(DAYLIGHT.at(behind, &[body]), Vec3::ONE);
        assert_eq!(NIGHT_SKY.at(behind, &[]), NIGHT);
        let red = NIGHT_SKY.at(behind, &[body]);
        assert!(red.x > NIGHT.x + 0.1 && red.x < 0.9 && red.z < NIGHT.z + 0.05, "{red}");
    }
}

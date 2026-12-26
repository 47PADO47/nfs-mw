//! Where the rain is that the renderer draws drop by drop (`docs/rain.md`). Drops only fall and drift with the wind: nothing
//! here moves them along with the camera or the car.
use blackbox_gfx::{RAIN_GROUPS, Rainfall};
use glam::{DVec3, Vec3};

/// How fast the smallest and the largest drops fall, metres a second.
const FALLS: [f32; 2] = [7.5, 11.0];
/// How much faster the heaviest rain comes down, in its own draught.
const DRAUGHT: f32 = 0.2;
/// How far drops stray from the wind, metres a second.
const STRAY: f32 = 0.45;
/// Seconds over which the camera's speed is smoothed, so that its shake does not shake the streaks.
const SMOOTH: f32 = 0.07;
/// A change of speed in one step that only a cut to another place makes, metres a second.
const CUT: f32 = 45.0;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Downpour {
    moved: [DVec3; RAIN_GROUPS],
    velocities: [Vec3; RAIN_GROUPS],
    gusts: DVec3,
    camera_velocity: Vec3,
    /// The step before was a cut.
    cut: bool,
    seconds: f64,
}

impl Downpour {
    /// `camera_moved` is how far the camera went in this step.
    pub fn update(&mut self, dt: f32, camera_moved: Vec3, amount: f32, wind: Vec3) {
        self.seconds += f64::from(dt);
        self.gusts += (wind * dt).as_dvec3();
        for (group, (velocity, moved)) in self.velocities.iter_mut().zip(&mut self.moved).enumerate() {
            let size = group as f32 / (RAIN_GROUPS - 1) as f32;
            let fall = (FALLS[0] + (FALLS[1] - FALLS[0]) * size) * (1.0 + DRAUGHT * amount);
            let (sin, cos) = (group as f32 * 2.4).sin_cos();
            *velocity = wind + Vec3::new(cos * STRAY, sin * STRAY, -fall);
            *moved += (*velocity * dt).as_dvec3();
        }
        let seen = camera_moved / dt;
        let cut = seen.distance(self.camera_velocity) >= CUT;
        // A cut is a jump of one step. What still holds in the next is the new speed, as after a restart at full speed.
        self.camera_velocity = match (cut, self.cut) {
            (false, _) => self.camera_velocity.lerp(seen, 1.0 - (-dt / SMOOTH).exp()),
            (true, false) => self.camera_velocity,
            (true, true) => seen,
        };
        self.cut = cut && !self.cut;
    }

    /// The rain of this frame, in `light`.
    pub fn rainfall(&self, amount: f32, [light, haze]: [Vec3; 2], night: f32, ground: f32) -> Rainfall {
        Rainfall {
            amount,
            velocities: self.velocities,
            moved: self.moved,
            camera_velocity: self.camera_velocity,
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

    #[test]
    fn a_drop_falls_past_a_fast_turning_camera_as_past_a_parked_one() {
        let (mut parked, mut driven) = (Downpour::default(), Downpour::default());
        let mut heading = 0.0f32;
        for step in 0..180 {
            heading += 0.02;
            let speed = if step < 60 { 55.0 } else { 20.0 };
            let ahead = Vec3::new(heading.cos(), heading.sin(), 0.0) * speed / 60.0;
            parked.update(1.0 / 60.0, Vec3::ZERO, 1.0, Vec3::new(2.0, 1.0, 0.0));
            driven.update(1.0 / 60.0, ahead, 1.0, Vec3::new(2.0, 1.0, 0.0));
        }
        assert_eq!((parked.moved, parked.velocities), (driven.moved, driven.velocities));
        assert!(driven.camera_velocity.length() > 19.0);
        let fallen = driven.moved.map(|moved| moved.z / 3.0);
        assert!(fallen.iter().all(|fall| (-13.5..-7.0).contains(fall)), "{fallen:?}");
    }

    #[test]
    fn a_look_back_does_not_stretch_the_streaks() {
        let mut rain = Downpour::default();
        for _ in 0..60 {
            rain.update(1.0 / 60.0, Vec3::X * 0.5, 0.5, Vec3::ZERO);
        }
        let before = rain.camera_velocity;
        rain.update(1.0 / 60.0, Vec3::X * -12.0, 0.5, Vec3::ZERO);
        assert_eq!(rain.camera_velocity, before);
    }

    #[test]
    fn a_restart_at_full_speed_forgets_that_speed() {
        let mut rain = Downpour::default();
        for _ in 0..60 {
            rain.update(1.0 / 60.0, Vec3::Y * 1.2, 1.0, Vec3::ZERO);
        }
        assert!(rain.camera_velocity.y > 70.0);
        rain.update(1.0 / 60.0, Vec3::X * 900.0, 1.0, Vec3::ZERO);
        for _ in 0..2 {
            rain.update(1.0 / 60.0, Vec3::ZERO, 1.0, Vec3::ZERO);
        }
        assert_eq!(rain.camera_velocity, Vec3::ZERO);
    }
}

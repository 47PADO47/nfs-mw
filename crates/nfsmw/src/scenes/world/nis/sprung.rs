//! The springs of a car on its channel **[ours]** (docs/specs/nis-events-3.md section 3). `road_pose.rs` stands the body on
//! the four points its tyres touch, so a kerb or a seam in the road under one tyre tilts the whole car from one frame to
//! the next. A body on springs takes up such a step over a few hundredths of a second while its wheels follow the road.
use super::cars::{CarSpot, Target};
use glam::{Quat, Vec3};

/// The stiffness of the springs, per second; critically damped.
const STIFFNESS: f32 = 25.0;
/// How fast the body's own height (m/s²), pitch and roll (rad/s²) can change speed before the springs take the rest.
const FREE: [f32; 3] = [60.0, 20.0, 20.0];
/// The most the springs give: height (m), pitch and roll (rad). A larger step is another deck or a cut.
const GIVE: [f32; 3] = [0.06, 0.05, 0.05];
/// A car that moves farther than this in one frame was cut to another place.
const CUT_JUMP: f32 = 5.0;

/// One spring: what it follows, how fast that moves, and how far the body lags behind it and how fast it catches up.
#[derive(Debug, Default, Clone, Copy)]
struct Spring {
    at: f32,
    /// Unknown until it was seen to move once.
    speed: Option<f32>,
    lag: f32,
    rate: f32,
}

impl Spring {
    fn step(&mut self, at: f32, dt: f32, free: f32, give: f32) -> f32 {
        let moved = at - self.at;
        self.at = at;
        let speed = self.speed.unwrap_or(moved / dt);
        let speed_now = speed + (moved / dt - speed).clamp(-free * dt, free * dt);
        self.speed = Some(speed_now);
        let taken = moved - speed_now * dt;
        if (moved - speed * dt).abs() > give * 3.0 {
            *self = Self { at, ..Self::default() };
            return 0.0;
        }
        let (lag, rate) = (self.lag - taken, self.rate);
        // The exact critically damped motion over `dt`.
        let (decay, push) = ((-STIFFNESS * dt).exp(), rate + STIFFNESS * lag);
        self.lag = ((lag + push * dt) * decay).clamp(-give, give);
        self.rate = (rate - STIFFNESS * push * dt) * decay;
        self.lag
    }
}

#[derive(Debug)]
struct Body {
    target: Target,
    at: Vec3,
    springs: [Spring; 3],
}

/// Moves the tyres of a car that went to `spot` back to the heights `rest`, as far as a wheel goes up and `droop` down.
pub(super) fn keep_tyres(
    spot: &CarSpot,
    travel: &mut [f32; 4],
    rest: [f32; 4],
    (treads, scale): ([Vec3; 4], f32),
    droop: f32,
) {
    for i in 0..4 {
        let moved = (spot.rotation * treads[i]).z + spot.position.z - rest[i];
        travel[i] = (travel[i] - moved / scale).clamp(-droop, 0.25);
    }
}

#[derive(Debug, Default)]
pub(super) struct Sprung(Vec<Body>);

impl Sprung {
    /// The car lost its channel or its place on the road: its springs start again.
    pub(super) fn forget(&mut self, target: Target) {
        self.0.retain(|body| body.target != target);
    }

    /// Lets the body of the car `target`, placed at `spot` with its tyres at `travel`, take up the road's steps over the
    /// `dt` scene seconds since the last frame. The tyres stay where they were.
    pub(super) fn follow(
        &mut self,
        target: Target,
        spot: &mut CarSpot,
        travel: &mut [f32; 4],
        (treads, scale): ([Vec3; 4], f32),
        dt: f32,
    ) {
        let height = |axis: Vec3| (spot.rotation * axis).z.clamp(-1.0, 1.0).asin();
        let now = [spot.position.z, height(Vec3::X), height(Vec3::Y)];
        let at = spot.position;
        let known = self.0.iter_mut().find(|b| b.target == target);
        let Some(body) = known.filter(|b| (b.at - at).truncate().length() <= CUT_JUMP) else {
            self.forget(target);
            self.0.push(Body { target, at, springs: now.map(|at| Spring { at, ..Spring::default() }) });
            return;
        };
        body.at = at;
        let lags: [f32; 3] = std::array::from_fn(|i| match dt > 0.0 {
            true => body.springs[i].step(now[i], dt, FREE[i], GIVE[i]),
            false => body.springs[i].lag,
        });
        let rest = treads.map(|p| (spot.rotation * p).z + spot.position.z);
        spot.position.z += lags[0];
        spot.rotation *= Quat::from_rotation_y(-lags[1]) * Quat::from_rotation_x(lags[2]);
        keep_tyres(spot, travel, rest, (treads, scale), 0.25);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TREADS: [Vec3; 4] = [
        Vec3::new(1.3, 0.8, -0.5),
        Vec3::new(1.3, -0.8, -0.5),
        Vec3::new(-1.3, -0.8, -0.5),
        Vec3::new(-1.3, 0.8, -0.5),
    ];

    /// The largest change of the height and of the tilt in one frame of a drive over `road`, which gives the body's height and
    /// roll at a time.
    fn drive(fps: f32, road: impl Fn(f32) -> (f32, f32)) -> (f32, f32, CarSpot) {
        let mut sprung = Sprung::default();
        let (mut z, mut tilt, mut last): (f32, f32, Option<CarSpot>) = (0.0, 0.0, None);
        for frame in 0..fps as usize {
            let time = frame as f32 / fps;
            let (height, roll) = road(time);
            let placed =
                CarSpot { position: Vec3::new(20.0 * time, 0.0, height), rotation: Quat::from_rotation_x(roll) };
            let (mut spot, mut travel) = (placed, [0.0; 4]);
            sprung.follow(Target::Player, &mut spot, &mut travel, (TREADS, 1.0), 1.0 / fps);
            for i in 0..4 {
                let tyre = |s: CarSpot, up: f32| (s.position + s.rotation * TREADS[i]).z + up;
                assert!((tyre(spot, travel[i]) - tyre(placed, 0.0)).abs() < 1e-3, "the tyre left the road");
            }
            if let Some(last) = last {
                z = z.max((spot.position.z - last.position.z).abs());
                tilt = tilt.max(spot.rotation.angle_between(last.rotation));
            }
            last = Some(spot);
        }
        (z, tilt, last.expect("a frame was drawn"))
    }

    #[test]
    fn a_seam_tilts_the_body_over_several_frames_and_it_ends_on_the_road() {
        // A frame of a thirtieth is as long as the springs take.
        for (fps, share) in [(60.0, 0.7), (116.0, 0.4)] {
            let roll = 0.03;
            let (z, tilt, end) = drive(fps, |t| if t < 0.3 { (0.0, 0.0) } else { (0.025, roll) });
            assert!(tilt < roll * share && z < 0.025 * share, "{fps}: {tilt} {z}");
            assert!(
                (end.position.z - 0.025).abs() < 1e-3 && end.rotation.angle_between(Quat::from_rotation_x(roll)) < 1e-3
            );
        }
    }

    #[test]
    fn a_steady_climb_leaves_no_lag_and_another_deck_is_taken_at_once() {
        let (_, _, end) = drive(116.0, |t| (3.0 * t, 0.0));
        assert!((end.position.z - 3.0 * 115.0 / 116.0).abs() < 1e-3);
        let (step, ..) = drive(116.0, |t| (if t < 0.3 { 0.0 } else { 4.0 }, 0.0));
        assert!((step - 4.0).abs() < 1e-3);
    }
}

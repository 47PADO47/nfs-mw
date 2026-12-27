//! The opening's two racers over a crest **[ours]** (docs/specs/nis-handoffs.md, "Opening crest"). The clip gives a car its
//! place on the map and `road_pose.rs` stands it on the road there. Where the road falls away faster than a car can, each
//! axle flies on its own until it meets the road again. The front leaves a wheelbase before the rear and has fallen longer,
//! so the nose goes up over the crest and tips down steadily in the air.
use super::cars::{CarSpot, Target};
use super::sprung::keep_tyres;
use glam::{Quat, Vec3};

/// The observed acceleration includes gravity and the chase's aerodynamic load.
const FALL: f32 = 23.5;
/// A car that moves farther than this in one frame was cut to another place, and a road this far below is another deck.
const CUT_JUMP: f32 = 5.0;
const DECK: f32 = 3.0;
/// The steepest climb a car leaves the road with, and the fastest a car drives (m/s): beyond them the clip jumped.
const STEEPEST: f32 = 0.25;
const FASTEST: f32 = 120.0;
/// How far a wheel hangs down in the air, and how high an axle counts as off the road, in metres.
const DROOP: f32 = 0.1;
const CLEAR: f32 = 0.05;

#[derive(Debug)]
struct Flight {
    target: Target,
    at: Vec3,
    /// The road's rise per metre along the car.
    slope: f32,
    /// How fast the front axle climbed as it left the road: the rear leaves from the same place.
    lip: f32,
    /// The height of the front and the rear axle, and how fast one in the air climbs.
    height: [f32; 2],
    air: [Option<f32>; 2],
    clear: bool,
}

#[derive(Debug, Default)]
pub(super) struct Flights(Vec<Flight>);

impl Flights {
    pub(super) fn airborne(&self, target: Target) -> bool {
        self.0.iter().any(|flight| flight.target == target && flight.clear)
    }

    /// Lets the car `target`, stood on the road at `spot` with its tyres at `travel`, fly where the road fell away in the `dt`
    /// scene seconds since the last frame.
    pub(super) fn follow(
        &mut self,
        target: Target,
        spot: &mut CarSpot,
        travel: &mut [f32; 4],
        (treads, scale): ([Vec3; 4], f32),
        (attached, dt): (bool, f32),
    ) {
        let axles = [treads[0].x + treads[1].x, treads[2].x + treads[3].x].map(|x| x * 0.5);
        let forward = spot.rotation * Vec3::X;
        let road = axles.map(|x| spot.position.z + forward.z * x);
        let along = forward.truncate();
        let slope = forward.z / along.length().max(0.1);
        let fresh = Flight { target, at: spot.position, slope, lip: 0.0, height: road, air: [None; 2], clear: false };
        let known = self.0.iter_mut().find(|flight| flight.target == target);
        let Some(flight) = known else { return self.0.push(fresh) };
        let moved = (spot.position - flight.at).truncate();
        let run = moved.dot(along.normalize_or_zero());
        if !attached || axles[0] - axles[1] < 1.0 || moved.length() > CUT_JUMP.min(FASTEST * dt.max(1e-3)) {
            *flight = fresh;
            return;
        }
        if dt > 0.0 {
            let climb = (run / dt * flight.slope).min(run.abs() / dt * STEEPEST);
            let start = [climb, if flight.air[0].is_some() { flight.lip } else { climb }];
            if flight.air[0].is_none() {
                flight.lip = climb;
            }
            for axle in 0..2 {
                let speed = flight.air[axle].unwrap_or(start[axle]);
                let height = flight.height[axle] + dt * (speed - 0.5 * FALL * dt);
                let flies = height > road[axle] && height - road[axle] < DECK;
                flight.air[axle] = flies.then_some(speed - FALL * dt);
                flight.height[axle] = if flies { height } else { road[axle] };
            }
            (flight.at, flight.slope) = (spot.position, slope);
            flight.clear = (0..2).all(|axle| flight.height[axle] - road[axle] > CLEAR);
        }
        if flight.air == [None; 2] {
            return;
        }
        let [front, rear] = flight.height;
        let rise = ((front - rear) / (axles[0] - axles[1])).clamp(-0.5, 0.5);
        let rest = treads.map(|p| (spot.rotation * p).z + spot.position.z);
        spot.position.z = rear - rise * axles[1];
        spot.rotation *= Quat::from_rotation_y(forward.z.asin() - rise.asin());
        keep_tyres(spot, travel, rest, (treads, scale), DROOP);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TREADS: [Vec3; 4] =
        [Vec3::new(1.4, 0.8, 0.0), Vec3::new(1.4, -0.8, 0.0), Vec3::new(-1.3, -0.8, 0.0), Vec3::new(-1.3, 0.8, 0.0)];
    const SPEED: f32 = 50.0;

    /// The poses of a drive at [`SPEED`] over a road that climbs by `slope` for 25 m and is level from there on.
    fn drive(hz: u32, slope: f32) -> Vec<(f32, f32)> {
        let mut flights = Flights::default();
        let road = |x: f32| x.min(25.0) * slope;
        let dt = 1.0 / hz as f32;
        (0..hz * 2)
            .map(|step| {
                let x = SPEED * dt * step as f32;
                let (front, rear) = (road(x + 1.4), road(x - 1.3));
                let rise = (front - rear) / 2.7;
                let rotation = Quat::from_rotation_y(-rise.asin());
                let mut spot = CarSpot { position: Vec3::new(x, 0.0, rear + rise * 1.3), rotation };
                flights.follow(Target::Player, &mut spot, &mut [0.0; 4], (TREADS, 1.0), (true, dt));
                (spot.position.z, (spot.rotation * Vec3::X).z.asin().to_degrees())
            })
            .collect()
    }

    #[test]
    fn a_car_flies_off_a_crest_and_its_nose_tips_down_steadily() {
        for hz in [30, 60, 116] {
            let drawn = drive(hz, 0.14);
            let peak = drawn.iter().map(|p| p.0).fold(0.0, f32::max);
            assert!((peak - 25.0 * 0.14 - 1.04).abs() < 0.2, "{hz}: {peak}");
            let pitch = |time: f32| drawn[(time * hz as f32) as usize].1;
            let rate = (pitch(0.8) - pitch(0.6)) / 0.2;
            // At 30 a second the rear leaves one or two whole frames later.
            assert!((-32.0..if hz == 30 { -15.0 } else { -20.0 }).contains(&rate), "{hz}: {rate} degrees a second");
            assert!(pitch(0.8) < 2.0, "the nose is on its way down");
            let last = drawn.last().unwrap();
            assert!((last.0 - 3.5).abs() < 1e-3 && last.1.abs() < 1e-2, "{hz}: it stands on the road again");
        }
    }

    #[test]
    fn a_level_road_a_steady_climb_and_a_cut_do_not_fly() {
        for slope in [0.0, 0.1] {
            let drawn = drive(116, slope);
            let on_road =
                drawn.iter().enumerate().take(50).all(|(i, p)| (p.0 - i as f32 * SPEED / 116.0 * slope).abs() < 0.01);
            assert!(on_road);
        }
        let mut flights = Flights::default();
        let climbing = Quat::from_rotation_y(-0.14);
        for x in [0.0, 100.0] {
            let mut spot = CarSpot { position: Vec3::X * x, rotation: climbing };
            flights.follow(Target::Player, &mut spot, &mut [0.0; 4], (TREADS, 1.0), (true, 0.01));
            assert_eq!(spot.position.z, 0.0);
        }
        assert!(!flights.airborne(Target::Player));
    }
}

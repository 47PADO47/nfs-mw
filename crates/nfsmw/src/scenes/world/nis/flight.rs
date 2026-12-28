//! The opening's two racers over a crest **[ours]** (docs/specs/nis-handoffs.md, "Opening crest"). The clip gives a car its
//! place on the map and `road_pose.rs` stands it on the road there. Where the road falls away faster than a car can, the
//! front axle flies until it meets the road again. The front leaves a wheelbase before the rear, so the nose goes up over
//! the crest and then tips down at a steady rate until the front lands.
use super::cars::{CarSpot, Target};
use super::sprung::keep_tyres;
use glam::{Quat, Vec3};

/// The observed acceleration includes gravity and the chase's aerodynamic load.
pub(super) const FALL: f32 = 23.5;
/// A car that moves farther than this in one frame was cut to another place, and a road this far below is another deck.
const CUT_JUMP: f32 = 5.0;
pub(super) const DECK: f32 = 3.0;
/// The steepest climb a car leaves the road with, and the fastest a car drives (m/s): beyond them the clip jumped.
const STEEPEST: f32 = 0.25;
const FASTEST: f32 = 120.0;
/// How far a wheel hangs down in the air, and how high an axle counts as off the road, in metres.
pub(super) const DROOP: f32 = 0.1;
const CLEAR: f32 = 0.05;
/// The slowest a car turns for in the air (m/s): the rear follows the front's arc a wheelbase later.
const SLOWEST: f32 = 15.0;

#[derive(Debug)]
struct Flight {
    target: Target,
    at: Vec3,
    /// The road's rise per metre along the car.
    slope: f32,
    /// The height of the front and the rear axle, and how fast one in the air climbs.
    height: [f32; 2],
    air: [Option<f32>; 2],
    /// The rise of the body from the rear to the front axle while the front is clear of the road.
    tip: Option<f32>,
    clear: bool,
    /// Bank at the lip and pitch rate as the front axle leaves a descending road.
    departure: Option<(f32, f32)>,
    landing: Option<super::landing::Landing>,
}

#[derive(Debug, Default)]
pub(super) struct Flights(Vec<Flight>);

impl Flights {
    pub(super) fn airborne(&self, target: Target) -> bool {
        self.0.iter().any(|flight| flight.target == target && flight.clear)
    }

    pub(super) fn grounded(&self, target: Target) -> [bool; 4] {
        self.0
            .iter()
            .find(|f| f.target == target)
            .and_then(|f| f.landing.as_ref())
            .map_or([true; 4], super::landing::Landing::contacts)
    }

    /// Lets the car `target`, stood on the road at `spot` with its tyres at `travel`, fly where the road fell away in the `dt`
    /// scene seconds since the last frame. True when the landing already accounts for the springs.
    pub(super) fn follow(
        &mut self,
        target: Target,
        spot: &mut CarSpot,
        travel: &mut [f32; 4],
        (treads, scale): ([Vec3; 4], f32),
        (attached, dt): (bool, f32),
        spec: Option<&blackbox_vehicle::VehicleSpec>,
    ) -> bool {
        let axles = [treads[0].x + treads[1].x, treads[2].x + treads[3].x].map(|x| x * 0.5);
        let forward = spot.rotation * Vec3::X;
        let road = axles.map(|x| spot.position.z + forward.z * x);
        let along = forward.truncate();
        let slope = forward.z / along.length().max(0.1);
        let fresh = Flight {
            target,
            at: spot.position,
            slope,
            height: road,
            air: [None; 2],
            tip: None,
            clear: false,
            departure: None,
            landing: None,
        };
        let known = self.0.iter_mut().find(|flight| flight.target == target);
        let Some(flight) = known else {
            self.0.push(fresh);
            return false;
        };
        let moved = (spot.position - flight.at).truncate();
        let run = moved.dot(along.normalize_or_zero());
        if !attached || axles[0] - axles[1] < 1.0 || moved.length() > CUT_JUMP.min(FASTEST * dt.max(1e-3)) {
            *flight = fresh;
            return false;
        }
        if let (Some(landing), Some(spec)) = (&mut flight.landing, spec) {
            flight.at = spot.position;
            if let Some(clear) = landing.step(spot, travel, (treads, scale), moved, dt, spec) {
                flight.clear = clear;
                return true;
            }
            *flight = fresh;
            return false;
        }
        if dt > 0.0 {
            let base = axles[0] - axles[1];
            let before = flight.height;
            let fly = |axle: usize, speed: f32| {
                let height = before[axle] + dt * (speed - 0.5 * FALL * dt);
                (height > road[axle] && height - road[axle] < DECK).then_some((height, speed - FALL * dt))
            };
            let climb = (run / dt * flight.slope).min(run.abs() / dt * STEEPEST);
            if flight.air[0].is_none() {
                let bank = (spot.rotation * Vec3::Y).z;
                flight.departure =
                    (spec.is_some() && climb < 0.0 && run > SLOWEST * dt).then_some((bank, -FALL * dt / run));
            }
            let front = fly(0, flight.air[0].unwrap_or(climb));
            flight.height[0] = front.map_or(road[0], |f| f.0);
            flight.air[0] = front.map(|f| f.1);
            flight.tip = match (front, flight.tip) {
                (None, _) => None,
                (Some((height, _)), None) if height - road[0] <= CLEAR => None,
                (Some(_), tip) => {
                    let rate = flight.departure.map_or_else(|| -FALL / (run / dt).max(SLOWEST), |(_, rate)| rate);
                    Some(tip.unwrap_or((before[0] - before[1]) / base) + rate * dt)
                }
            };
            // The road only ever holds the rear up: a touch does not throw it and does not stop the turn.
            let rear = match flight.tip {
                Some(tip) => Some(flight.height[0] - base * tip)
                    .filter(|&height| height > road[1])
                    .map(|height| (height, (height - before[1]) / dt)),
                None => flight.air[1].and_then(|speed| fly(1, speed)),
            };
            flight.height[1] = rear.map_or(road[1], |r| r.0);
            flight.air[1] = rear.map(|r| r.1);
            (flight.at, flight.slope) = (spot.position, slope);
            flight.clear = (0..2).all(|axle| flight.height[axle] - road[axle] > CLEAR);
        }
        if flight.air == [None; 2] {
            return false;
        }
        if let (Some((bank, rate)), Some(speed), Some(tip), Some(spec)) =
            (flight.departure, flight.air[0], flight.tip, spec)
            && (0..2).all(|i| flight.height[i] - road[i] > DROOP)
        {
            let at = Vec3::new(flight.height[0] - axles[0] * tip, tip, bank);
            let velocity = Vec3::new(speed - axles[0] * rate, rate, 0.0);
            let mut landing = super::landing::Landing::new(at, velocity, *spot, *travel);
            let clear = landing.step(spot, travel, (treads, scale), moved, 0.0, spec);
            if let Some(clear) = clear {
                flight.clear = clear;
                flight.landing = Some(landing);
                return true;
            }
        }
        let [front, rear] = flight.height;
        let rise = ((front - rear) / (axles[0] - axles[1])).clamp(-0.5, 0.5);
        let rest = treads.map(|p| (spot.rotation * p).z + spot.position.z);
        spot.position.z = rear - rise * axles[1];
        spot.rotation *= Quat::from_rotation_y(forward.z.asin() - rise.asin());
        keep_tyres(spot, travel, rest, (treads, scale), DROOP);
        false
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
        drive_over(hz, |x| x.min(25.0) * slope)
    }

    fn drive_over(hz: u32, road: impl Fn(f32) -> f32) -> Vec<(f32, f32)> {
        let mut flights = Flights::default();
        let dt = 1.0 / hz as f32;
        (0..hz * 2)
            .map(|step| {
                let x = SPEED * dt * step as f32;
                let (front, rear) = (road(x + 1.4), road(x - 1.3));
                let rise = (front - rear) / 2.7;
                let rotation = Quat::from_rotation_y(-rise.asin());
                let mut spot = CarSpot { position: Vec3::new(x, 0.0, rear + rise * 1.3), rotation };
                flights.follow(Target::Player, &mut spot, &mut [0.0; 4], (TREADS, 1.0), (true, dt), None);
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
            assert!((-32.0..-20.0).contains(&rate), "{hz}: {rate} degrees a second");
            assert!(pitch(0.8) < 2.0, "{hz}: the nose is on its way down, {}", pitch(0.8));
            let last = drawn.last().unwrap();
            assert!((last.0 - 3.5).abs() < 1e-3 && last.1.abs() < 1e-2, "{hz}: it stands on the road again");
        }
    }

    /// A round top the car only just leaves: the rear touches the road while the front is in the air. It must not be thrown up
    /// again each time, which stood a car on its nose (-25 degrees; the original's Mustang tips to -3).
    #[test]
    fn a_rear_that_touches_a_round_crest_is_not_thrown_up() {
        for hz in [30, 60, 116] {
            let drawn = drive_over(hz, |x| {
                let over = (x - 25.0).clamp(0.0, 26.0);
                x.min(25.0) * 0.14 + 0.14 * over - over * over / 230.0
            });
            let lowest = drawn.iter().map(|p| p.1).fold(0.0, f32::min);
            assert!((-6.0..-2.0).contains(&lowest), "{hz}: the nose tips to {lowest}");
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
            flights.follow(Target::Player, &mut spot, &mut [0.0; 4], (TREADS, 1.0), (true, 0.01), None);
            assert_eq!(spot.position.z, 0.0);
        }
        assert!(!flights.airborne(Target::Player));
    }

    #[test]
    fn dropping_away_after_a_gentle_descent_keeps_the_takeoff_rate_until_contact() {
        let spec = blackbox_vehicle::VehicleSpec::example();
        for hz in [30, 60, 120, 144] {
            let dt = 1.0 / hz as f32;
            let mut flights = Flights::default();
            let mut airborne = 0;
            let mut previous = None;
            let road = |x: f32| -0.01 * x - (x - 10.0).max(0.0) * 0.18;
            let mut x = 0.0;
            for step in 0..hz {
                let t = step as f32 * dt;
                x += dt * if t < 0.38 { SPEED } else { SPEED * 0.5 };
                let (front, rear) = (road(x + 1.4), road(x - 1.3));
                let rise = (front - rear) / 2.7;
                let rotation = Quat::from_rotation_y(-rise.asin());
                let mut spot = CarSpot { position: Vec3::new(x, 0.0, rear + rise * 1.3), rotation };
                flights.follow(Target::Player, &mut spot, &mut [0.0; 4], (TREADS, 1.0), (true, dt), Some(&spec));
                if !(0.33..0.51).contains(&t) {
                    continue;
                }
                assert!(flights.airborne(Target::Player));
                let tip = (spot.rotation * Vec3::X).z;
                if let Some(last) = previous {
                    let rate: f32 = (tip - last) / dt;
                    assert!((rate + FALL / SPEED).abs() < 0.01, "{hz} Hz, t={t}, rate {rate}");
                }
                previous = Some(tip);
                airborne += 1;
            }
            assert!(airborne > 2);
            let mut cut = CarSpot { position: Vec3::new(200.0, 5.0, 0.0), rotation: Quat::IDENTITY };
            assert!(!flights.follow(Target::Player, &mut cut, &mut [0.0; 4], (TREADS, 1.0), (true, dt), Some(&spec)));
            assert!(!flights.airborne(Target::Player));
            assert_eq!(cut.position.z, 0.0);
        }
    }
}

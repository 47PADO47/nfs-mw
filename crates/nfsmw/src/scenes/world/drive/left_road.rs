//! Noticing early that the car has left the road between the cities (`docs/specs/carbon-world.md`, "Falling off it"). It runs
//! along cliffs and over the sea, with no ground beside it to land on, so [`fall`](super::fall) lets a car drop out of sight
//! first. Everywhere else that watch alone decides.

use blackbox_collision::CollisionWorld;
use nfsmw_data::world::carbon::between_the_cities;

use super::Drive;
use super::reset_trail::Crumb;
use crate::scenes::world::road;

/// A car this far under the last road it stood on, with no road below it, has left it (metres).
const DROP: f32 = 4.0;
/// With its wheels down and a road this near its height, it is on that road (metres).
const ON: f32 = 1.5;
/// A road this far below still catches it: the canyon road passes under itself (metres).
const REACH: f32 = 60.0;
/// On the shoulder of a road the car has not left it: a road is looked for at these distances from the car, all round it, and
/// no higher above it than this (metres).
const BESIDE: [f32; 3] = [4.0, 8.0, 12.0];
const ABOVE: f32 = 3.0;
/// How long that must last (seconds).
const SECONDS: f32 = 0.25;

#[derive(Debug, Default)]
pub struct LeftRoad {
    seconds: f32,
    /// Where the car last had its wheels on a road.
    last: Option<Crumb>,
}

impl LeftRoad {
    /// One step for a car at `height` that last stood on a road at `last_road`. `is_at_a_road` tells whether one is there to
    /// catch it or is beside it, and is only asked when the car is that far down. True once it has left the road.
    pub fn update(&mut self, dt: f32, height: f32, last_road: f32, is_at_a_road: impl FnOnce() -> bool) -> bool {
        if height > last_road - DROP || is_at_a_road() {
            self.seconds = 0.0;
            return false;
        }
        self.seconds += dt;
        if self.seconds < SECONDS {
            return false;
        }
        self.seconds = 0.0;
        true
    }
}

/// Whether a road lies below a car, near enough to catch it, or beside it at its height. `road_at` gives the height of the
/// road at a place.
fn is_at_a_road([x, y, height]: [f32; 3], road_at: impl Fn(f32, f32) -> Option<f32>) -> bool {
    if road_at(x, y).is_some_and(|below| below > height - REACH) {
        return true;
    }
    let mut around = BESIDE.into_iter().flat_map(|reach| {
        (0..8).map(move |i| {
            let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            [x + cos * reach, y + sin * reach]
        })
    });
    around.any(|[x, y]| road_at(x, y).is_some_and(|beside| beside > height - ABOVE))
}

impl Drive {
    /// Puts a car that has left the road between the cities back on it, where it drove off.
    pub(super) fn check_left_road(&mut self, collision: &CollisionWorld, dt: f32) {
        let at = self.current.position;
        if self.request.is_some() || !crate::carbon_city::joined() || !between_the_cities([at.x, at.y]) {
            return;
        }
        let road_at = |x: f32, y: f32| road::height_below(collision, x, y, at.z + ABOVE);
        if self.telemetry.wheels_on_ground >= 3 && road_at(at.x, at.y).is_some_and(|road| (road - at.z).abs() < ON) {
            self.left_road.last = Some(Crumb { position: at, heading: self.heading() });
        }
        let Some(last) = self.left_road.last else { return };
        if !self.left_road.update(dt, at.z, last.position.z, || is_at_a_road([at.x, at.y, at.z], road_at)) {
            return;
        }
        log::info!("the car left the road at ({:.0}, {:.0}, {:.0}); putting it back", at.x, at.y, at.z);
        // The trail takes any ground the car had all wheels on, so it may lead down the hill beside the road.
        let crumb = self.reset.trail.oldest().filter(|crumb| crumb.position.z > last.position.z - DROP).unwrap_or(last);
        self.reset_to(crumb);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// The seconds until a car that falls from a road at height 100 is put back, if it ever is.
    fn falls(road_below: Option<f32>) -> Option<f32> {
        let mut watch = LeftRoad::default();
        (1..600).map(|step| step as f32 * DT).find(|t| {
            let height = 100.0 - 4.9 * t * t;
            let road_at = |_: f32, _: f32| road_below;
            watch.update(DT, height, 100.0, || is_at_a_road([0.0, 0.0, height], road_at))
        })
    }

    #[test]
    fn a_car_over_the_edge_is_put_back_in_little_over_a_second() {
        let after = falls(None).unwrap();
        assert!((1.0..1.3).contains(&after), "{after}");
    }

    #[test]
    fn a_road_below_catches_a_jump() {
        let mut watch = LeftRoad::default();
        let caught = || is_at_a_road([0.0, 0.0, 90.0], |_, _| Some(60.0));
        assert!((0..300).all(|_| !watch.update(DT, 90.0, 100.0, caught)));
        assert!(falls(Some(-200.0)).is_some(), "a road far down is not where the car will land");
    }

    #[test]
    fn driving_down_the_shoulder_is_not_leaving_the_road() {
        // The road runs north, its edge 5 m east of the car.
        let beside = |edge: f32| move |x: f32, _: f32| (x > 5.0).then_some(edge);
        assert!(is_at_a_road([0.0, 0.0, 90.0], beside(91.0)));
        assert!(!is_at_a_road([0.0, 0.0, 90.0], beside(80.0)), "that road lies below the slope");
    }

    #[test]
    fn a_car_near_the_height_of_its_road_has_not_left_it() {
        let mut watch = LeftRoad::default();
        assert!((0..300).all(|_| !watch.update(DT, 97.0, 100.0, || panic!("not far down"))));
    }

    #[test]
    fn it_counts_again_after_a_road_passed_below() {
        let mut watch = LeftRoad::default();
        assert!((0..14).all(|_| !watch.update(DT, 90.0, 100.0, || false)));
        assert!(!watch.update(DT, 90.0, 100.0, || true));
        assert!((0..14).all(|_| !watch.update(DT, 90.0, 100.0, || false)));
    }
}

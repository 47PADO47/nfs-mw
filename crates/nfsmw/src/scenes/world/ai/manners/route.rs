//! The lane a car is going to follow, as a line of points, and what stands or drives on it.

use blackbox_roads::{Body, RoadNav, Turn};
use glam::{Vec2, Vec3};

/// Room (metres) between the sides of two cars that pass without touching.
const SIDE_ROOM: f32 = 0.2;
/// Points nearer than this to the previous one, or behind it, are left out.
const SPACING: f32 = 0.5;

pub(super) fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// Something on the route.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Hit {
    /// Metres along the route from its start to the near side of the other car.
    pub at: f32,
    /// Its speed along the route, m/s; 0 for one that crosses or comes the other way.
    pub speed: f32,
    /// It drives the way the route goes.
    pub same_way: bool,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Route {
    points: Vec<Vec2>,
}

impl Route {
    pub fn of(points: impl IntoIterator<Item = Vec3>) -> Self {
        Self { points: points.into_iter().map(flat).collect() }
    }

    /// From the car along its trail to the cursor, and on through the junction ahead.
    pub fn follow(&mut self, body: &Body, nav: &RoadNav, turn: Option<&Turn>) {
        self.points.clear();
        let start = flat(body.position);
        self.points.push(start);
        let cookies = nav.trail().map_or(&[][..], |trail| trail.cookies());
        let behind = |p: Vec2| (p - start).dot(body.forward) <= SPACING && p.distance(start) < 20.0;
        let next = cookies.iter().rposition(|c| behind(flat(c.centre))).map_or(0, |i| i + 1);
        let mut way = body.forward;
        let ahead = cookies[next..].iter().map(|c| c.centre).chain([nav.position]);
        for point in ahead.chain(turn.into_iter().flat_map(|t| t.path.iter().copied())) {
            let step = flat(point) - self.points[self.points.len() - 1];
            if step.dot(way) < SPACING {
                continue;
            }
            way = step.normalize();
            self.points.push(flat(point));
        }
    }

    /// How far along the route the nearest point to `p` is, its distance to `p`, and the direction there.
    fn nearest(&self, p: Vec2) -> Option<(f32, f32, Vec2)> {
        let mut walked = 0.0;
        let mut best: Option<(f32, f32, Vec2)> = None;
        for pair in self.points.windows(2) {
            let piece = pair[1] - pair[0];
            let length = piece.length();
            if length < 1e-3 {
                continue;
            }
            let way = piece / length;
            let along = (p - pair[0]).dot(way).clamp(0.0, length);
            let off = p.distance(pair[0] + way * along);
            if best.is_none_or(|(_, b, _)| off < b) {
                best = Some((walked + along, off, way));
            }
            walked += length;
        }
        best
    }

    /// Where `body` is on the route of a car `half_width` wide, if it is in the way.
    pub fn meets(&self, body: &Body, half_width: f32) -> Option<Hit> {
        let axis = body.forward * (body.half_length - body.half_width).max(0.0);
        let centre = flat(body.position);
        let reach = half_width + body.half_width + SIDE_ROOM;
        [centre - axis, centre, centre + axis]
            .into_iter()
            .filter_map(|p| self.nearest(p))
            .filter(|&(at, off, _)| off < reach && at > 0.0)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(at, _, way)| Hit {
                at: at - body.half_width,
                speed: flat(body.velocity).dot(way).max(0.0),
                same_way: body.forward.dot(way) > 0.3,
            })
    }

    /// The point `ahead` metres further along the route than the point nearest to `from`.
    pub fn point_from(&self, from: Vec2, ahead: f32) -> Option<Vec2> {
        let mut left = self.nearest(from)?.0 + ahead;
        for pair in self.points.windows(2) {
            let length = pair[0].distance(pair[1]);
            if left <= length && length > 1e-3 {
                return Some(pair[0].lerp(pair[1], left / length));
            }
            left -= length;
        }
        self.points.last().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car(x: f32, z: f32, forward: Vec2, speed: f32) -> Body {
        Body {
            position: Vec3::new(x, 0.0, z),
            velocity: Vec3::new(forward.x, 0.0, forward.y) * speed,
            forward,
            half_width: 0.9,
            half_length: 2.2,
        }
    }

    /// North for 20 m, then east.
    fn corner() -> Route {
        Route::of([Vec3::ZERO, Vec3::new(0.0, 0.0, 20.0), Vec3::new(30.0, 0.0, 20.0)])
    }

    #[test]
    fn a_car_ahead_in_the_lane_is_met_at_its_rear() {
        let hit = corner().meets(&car(0.0, 12.0, Vec2::Y, 3.0), 0.9).unwrap();
        assert!((hit.at - 9.8).abs() < 0.01, "{hit:?}");
        assert!(hit.same_way && (hit.speed - 3.0).abs() < 1e-4);
    }

    #[test]
    fn a_car_round_the_corner_is_met_and_one_in_the_next_lane_is_not() {
        let hit = corner().meets(&car(10.0, 20.0, Vec2::X, 0.0), 0.9).unwrap();
        assert!((hit.at - 27.8).abs() < 0.01, "{hit:?}");
        assert_eq!(corner().meets(&car(3.8, 10.0, Vec2::NEG_Y, 10.0), 0.9), None);
        assert_eq!(corner().meets(&car(0.0, -8.0, Vec2::Y, 10.0), 0.9), None, "a car behind is not in the way");
    }

    #[test]
    fn a_crossing_car_counts_as_standing() {
        let hit = corner().meets(&car(0.5, 10.0, Vec2::X, 8.0), 0.9).unwrap();
        assert!(!hit.same_way && hit.speed < 1e-4);
    }

    #[test]
    fn the_steering_point_goes_round_the_corner() {
        let at = corner().point_from(Vec2::new(0.4, 15.0), 10.0).unwrap();
        assert!(at.distance(Vec2::new(5.0, 20.0)) < 1e-3, "{at}");
    }
}

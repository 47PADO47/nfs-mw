//! The steering target: the point a car aims at so that it follows the corridor of its trail.
//! Spec: `docs/specs/ai-road-nav-trail.md` (§3, §4).

use glam::{Vec2, Vec3};

use super::punch::{Body, Drift, punch_avoidables};
use super::{CUT, CUT_BEHIND, Cookie, Trail, cross, xz};

#[cfg(test)]
mod tests;

/// The car is "past" a cookie when it is on the far side of its cross-section; the cookies at least this
/// far ahead (widened when the car is out of bounds) start the visibility sweep.
const LOOK_MIN: f32 = 2.0;
const LOOK_MAX_TRAFFIC: f32 = 4.0;
const LOOK_MAX: f32 = 8.0;
const OUT_SCALE: f32 = 2.0;
const OUT_BOUNDS_TRAFFIC: f32 = 1.5;
const OUT_BOUNDS: f32 = 1.0;

/// What the sweep found.
#[derive(Debug, Clone, PartialEq)]
pub struct Occlusion {
    /// The trail interpolated at the car.
    pub current: Cookie,
    /// Index of the cookie the car has most recently passed.
    pub current_index: usize,
    /// Half the car's width plus how far its body sticks out of the corridor (large when off the road).
    pub out_of_bounds: f32,
    /// The view is blocked by the road's bend: -1 on the left, 1 on the right, 0 not at all.
    pub road: i8,
    /// The view is blocked by another car's cut: -1 left, 1 right, 0 not at all.
    pub avoidable: i8,
    /// The blocking cut is at or behind the car.
    pub from_behind: bool,
    /// The point that blocks the view (the cursor when nothing does).
    pub apex: Vec3,
    /// The width of the corridor at the apex.
    pub apex_width: f32,
    /// Where to steer: the cursor when nothing blocks the view, otherwise a point round the apex.
    pub position: Vec3,
    /// Speed of the car that blocks the view, along the road.
    pub trail_speed: f32,
    /// The car's speed towards the blocking point minus the blocker's.
    pub closing_speed: f32,
}

impl Occlusion {
    pub fn occluded(&self) -> bool {
        self.road != 0 || self.avoidable != 0
    }

    /// The curvature calculation projects velocity toward the adjusted aim point.
    pub fn speed_along_aim(&self, car: &Body) -> f32 {
        xz(car.velocity).dot(xz(self.position - car.position).normalize_or_zero())
    }
}

/// Finds the steering target of `car` on `trail`, with the cursor at `cursor` heading along `cursor_forward` and
/// other cars in `avoidables` (a bare body advertises the default avoidance radius). `traffic` selects the narrower look-ahead of traffic cars.
pub fn update_occluded_position(
    trail: &Trail,
    car: &Body,
    cursor: Vec3,
    cursor_forward: Vec3,
    avoidables: impl IntoIterator<Item: Into<super::Neighbour>>,
    traffic: bool,
    vehicle_half_width: f32,
) -> Option<Occlusion> {
    let cookies = trail.cookies();
    if cookies.is_empty() {
        return None;
    }
    let car2 = xz(car.position);
    let (look_max, out_bounds) = match traffic {
        true => (LOOK_MAX_TRAFFIC, OUT_BOUNDS_TRAFFIC),
        false => (LOOK_MAX, OUT_BOUNDS),
    };

    // Locate the car: the last cookie it has passed, and the first one far enough ahead to start the sweep.
    let (mut current, mut look, mut n) = (trail.current_index, LOOK_MIN, cookies.len());
    for (i, c) in cookies.iter().enumerate().skip(current) {
        let dot = c.forward.dot(car2 - xz(c.centre));
        if dot >= 0.0 {
            current = i;
            let lateral = c.lateral(car2);
            let out = out_bounds + (lateral - c.right_offset).max(c.left_offset - lateral);
            look = (look + OUT_SCALE * out.max(0.0)).min(look_max);
        } else if dot < -look {
            n = i;
            break;
        }
    }

    let blended = blend(cookies, current, car2);
    let lateral = blended.lateral(car2);
    let out_of_bounds = vehicle_half_width + (lateral - blended.right_offset).max(blended.left_offset - lateral);

    let mut out = Occlusion {
        current: blended,
        current_index: current,
        out_of_bounds,
        road: 0,
        avoidable: 0,
        from_behind: false,
        apex: cursor,
        apex_width: 0.0,
        position: cursor,
        trail_speed: 0.0,
        closing_speed: 0.0,
    };
    if n == cookies.len() {
        return Some(out);
    }

    // Cut holes for the other cars in a local copy of the cookies the sweep starts at.
    let mut local = cookies[n..].to_vec();
    let neighbours = super::neighbours::nearby(car, cursor, avoidables);
    let drift = Drift {
        offset: lateral,
        lateral_speed: xz(car.velocity).dot(blended.right_axis()),
        heading: xz(cursor_forward).normalize_or_zero(),
    };
    let blocker = punch_avoidables(&mut local, car, neighbours, traffic, vehicle_half_width, drift);
    let sweep = sweep(&local, car2, cursor);

    let Some((side, apex, cookie)) = sweep else { return Some(out) };
    let flags = local[cookie].flags;
    match flags & CUT != 0 {
        true => out.avoidable = side,
        false => out.road = side,
    }
    out.from_behind = out.avoidable != 0 && flags & CUT_BEHIND != 0;
    out.apex = Vec3::new(apex.x, local[cookie].centre.y, apex.y);
    out.apex_width = local[cookie].width().abs();
    if out.avoidable != 0 {
        out.trail_speed = blocker.map_or(0.0, |b| b.trail_speed);
        let toward = (apex - car2).normalize_or_zero();
        out.closing_speed = xz(car.velocity).dot(toward) - out.trail_speed;
    }
    out.position = aim_point(car2, apex, xz(cursor), &out, car);
    Some(out)
}

/// The trail interpolated between cookie `current` and the next at the car.
fn blend(cookies: &[Cookie], current: usize, car: Vec2) -> Cookie {
    let a = cookies[current];
    let dot_a = a.forward.dot(car - xz(a.centre)).max(0.0);
    let Some(b) = cookies.get(current + 1) else {
        let step = a.forward * dot_a;
        return Cookie {
            centre: a.centre + Vec3::new(step.x, 0.0, step.y),
            left: a.left + step,
            right: a.right + step,
            ..a
        };
    };
    let dot_b = a.forward.dot(car - xz(b.centre)).abs();
    // How far the car is from `a` towards `b`.
    let t = match dot_a + dot_b > 1e-6 {
        true => dot_a / (dot_a + dot_b),
        false => 0.0,
    }
    .clamp(0.0, 1.0);
    let mut c = a;
    c.centre = a.centre.lerp(b.centre, t);
    c.left = a.left.lerp(b.left, t);
    c.right = a.right.lerp(b.right, t);
    c.forward = a.forward.lerp(b.forward, t).try_normalize().unwrap_or(a.forward);
    // The scalar bounds use the opposite weight from the points (trail spec §4).
    c.left_offset = a.left_offset + (b.left_offset - a.left_offset) * (1.0 - t);
    c.right_offset = a.right_offset + (b.right_offset - a.right_offset) * (1.0 - t);
    c
}

impl Trail {
    /// The road beside `car`: the trail between the last section it has passed and the next one, which carries the
    /// height of the road there. `None` for an empty trail.
    pub fn beside(&self, car: Vec3) -> Option<Cookie> {
        let car = xz(car);
        let past = |cookie: &Cookie| cookie.forward.dot(car - xz(cookie.centre));
        let sections = self.cookies.iter().enumerate().skip(self.current_index);
        let near = sections.take_while(|(_, cookie)| past(cookie) >= -LOOK_MIN);
        let passed = near.filter(|(_, cookie)| past(cookie) >= 0.0).last().map(|(index, _)| index);
        let current = passed.unwrap_or(self.current_index);
        (current < self.cookies.len()).then(|| blend(&self.cookies, current, car))
    }
}

/// The visibility sweep ("string pulling" through the corridor). Returns the side the view is blocked
/// on (-1 left, 1 right), the blocking bound point and the index of its cookie, or `None` when the cursor is
/// visible.
fn sweep(cookies: &[Cookie], car: Vec2, cursor: Vec3) -> Option<(i8, Vec2, usize)> {
    let first = cookies.first()?;
    let (mut left, mut right) = (first.left - car, first.right - car);
    let (mut left_apex, mut right_apex) = ((first.left, 0), (first.right, 0));
    let mut blocked = None;
    for (k, c) in cookies.iter().enumerate().skip(1) {
        let (to_left, to_right) = (c.left - car, c.right - car);
        if cross(left, to_left) < 0.0 {
            (left, left_apex) = (to_left, (c.left, k));
        }
        if cross(right, to_right) > 0.0 {
            (right, right_apex) = (to_right, (c.right, k));
        }
        let to = xz(c.centre) - car;
        if cross(left, to) > 0.0 {
            blocked = Some((-1, left_apex.0, left_apex.1));
        } else if cross(right, to) < 0.0 {
            blocked = Some((1, right_apex.0, right_apex.1));
        }
        if cross(left, right) > 0.0 {
            return blocked;
        }
    }
    // A visible cursor supersedes an earlier centre outside the shrinking corridor.
    let to = xz(cursor) - car;
    if cross(left, to) > 0.0 {
        Some((-1, left_apex.0, left_apex.1))
    } else if cross(right, to) < 0.0 {
        Some((1, right_apex.0, right_apex.1))
    } else {
        None
    }
}

/// The point to steer at when the view is blocked: the cursor reflected through the apex, projected on the
/// bisector of the directions car-to-apex and cursor-to-apex, no further than the corridor is wide.
fn aim_point(car: Vec2, apex: Vec2, cursor: Vec2, o: &Occlusion, body: &Body) -> Vec3 {
    let car_to_apex = (apex - car).try_normalize().unwrap_or(Vec2::Y);
    let cursor_to_apex = (apex - cursor).try_normalize().unwrap_or(Vec2::NEG_Y);
    let bisector = (car_to_apex + cursor_to_apex).try_normalize().unwrap_or(cursor_to_apex);
    let desired = apex + cursor_to_apex * (car - apex).length();
    let width = o.apex_width;
    let mut length = (desired - apex).dot(bisector).min(width);
    if o.avoidable != 0 {
        let span = 2.0 * xz(body.velocity).dot(car_to_apex);
        let ratio = if span > 1e-6 { (o.closing_speed / span).clamp(0.0, 1.0) } else { 0.0 };
        length = (length * 2.0 * ratio).min(width);
    }
    let p = apex + bisector * length.clamp(0.0, width);
    Vec3::new(p.x, o.apex.y, p.y)
}

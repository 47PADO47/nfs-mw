//! Road positions for single-player starts and the extended field fallback.
//! Spec: `docs/specs/custom-race.md` section 4 ("A race of sixteen").

use glam::Vec3;
use nfsmw_data::gameplay::{Placement, world_heading};

use crate::scenes::world::{ai::TrafficWorld, road::Spawn, space};

/// A race marker may be above the entire vehicle placement ray, or under
/// the surface. Keep the marked x/y and heading, and still require collision.
pub(super) fn at_road_height(traffic: Option<&TrafficWorld>, mut spawn: Spawn) -> Spawn {
    let Some(traffic) = traffic else { return spawn };
    let (net, index) = traffic.road_graph();
    let point = Vec3::from(space::to_physics(spawn.position));
    let forward = Vec3::new(-spawn.heading.sin(), 0.0, spawn.heading.cos());
    let Some(hit) = blackbox_roads::closest_segment(net, index, point, forward, 1.0, Default::default()) else {
        return spawn;
    };
    let delta = hit.point - point;
    // The usual ray covers [height - 98, height + 2]. Spare a metre
    // for the difference between the centre line and the banked lane.
    if !(-97.0..=1.0).contains(&delta.y) && delta.x.hypot(delta.z) <= blackbox_roads::SEARCH_RADIUS {
        spawn.position.z = hit.point.y;
    }
    spawn
}

/// Stand a marker-relative intro on the grid's deck. The start marker can be far above
/// the tunnel floor even when every collision pack is present (ai-racers-route.md §3).
pub(super) fn intro_ground(
    traffic: Option<&TrafficWorld>,
    collision: &blackbox_collision::CollisionWorld,
    marker: Spawn,
) -> Option<f32> {
    let at = at_road_height(traffic, marker).position;
    space::ground_below(collision, at.x, at.y, at.z + 2.0, at.z - 98.0)
}

/// Walk the road behind the start, preserving marker overrides. A failed walk leaves the
/// whole fallback layout intact. The intro then replaces only slots with an authored pose.
/// See docs/specs/ai-racers-route.md, section 3.
pub(super) fn road_slots(
    traffic: Option<&TrafficWorld>,
    start: &Placement,
    opponents: &[super::setup::Opponent],
    plan: &mut [super::RacerPlan],
) {
    use blackbox_roads::{LaneType, NavKind, RoadNav, SplitMix};
    let Some(traffic) = traffic else { return };
    if plan.len() < 2 || plan.len() > 7 {
        return;
    }
    let (net, index) = traffic.road_graph();
    let back = -world_heading(start.heading_deg);
    let mut nav = RoadNav::new(NavKind::Direction, LaneType::Racing, Default::default());
    if !nav.init_at_point(net, index, start.position, back, false) {
        return;
    }
    nav.preserve_offset_at(net, start.position);
    let mut unused = SplitMix(0);
    let mut slots = Vec::with_capacity(plan.len() - 1);
    let mut side = 1.5;
    for (index, racer) in plan.iter().enumerate().skip(1) {
        if opponents[racer.grid_slot - 1].start.is_none() {
            nav.advance(net, 7.0, back, &mut unused);
            let forward = -nav.forward;
            if nav.dead_end || nav.forward.dot(back) <= 0.0 {
                return;
            }
            let lateral = Vec3::Y.cross(forward) * side;
            let point = nav.position + lateral;
            let alternate = space::to_render((nav.position - lateral).to_array());
            let position = space::to_render(point.to_array());
            let heading = (-forward.x).atan2(forward.z);
            slots.push((index, Spawn { position, heading }, alternate));
        }
        side = -side;
    }
    for (index, spawn, alternate) in slots {
        plan[index].spawn = spawn;
        plan[index].road_alternate = Some(alternate);
    }
}

impl super::RaceSession {
    /// Resolve rear positions only on a strict placement of the standing race grid.
    /// The human can occupy any slot, so use the same test for the entire field.
    pub(in crate::scenes::world) fn loaded_grid(
        &mut self,
        requested: Spawn,
        collision: &blackbox_collision::CollisionWorld,
    ) -> Spawn {
        if !matches!(self.stage, super::Stage::Loading { .. }) || self.plan.first().is_none_or(|r| r.spawn != requested)
        {
            return requested;
        }
        fit_to_ground(&mut self.plan, collision);
        self.plan[0].spawn
    }
}

pub(super) fn fit_to_ground(plan: &mut [super::RacerPlan], collision: &blackbox_collision::CollisionWorld) {
    for car in plan {
        let Some(alternate) = car.road_alternate.take() else { continue };
        let point = car.spawn.position;
        if space::ground_below(collision, point.x, point.y, point.z + 2.0, point.z - 98.0).is_some() {
            continue;
        }
        // Keep the car on this road. First try the slightly higher ray used by the late strict
        // placement, then the mirrored lateral position if the original lies over a gap.
        for at in [point, alternate] {
            if let Some(height) = space::ground_below(collision, at.x, at.y, at.z + 3.0, at.z - 3.0) {
                car.spawn.position = Vec3::new(at.x, at.y, height);
                break;
            }
        }
    }
}

/// Changes physical slots without changing racer IDs, car models or names.
pub(super) fn move_player(plan: &mut [super::RacerPlan], slot: usize) {
    if slot == 0 || slot >= plan.len() {
        return;
    }
    let (front, others) = plan.split_at_mut(1);
    let (player, other) = (&mut front[0], &mut others[slot - 1]);
    std::mem::swap(&mut player.spawn, &mut other.spawn);
    std::mem::swap(&mut player.road_alternate, &mut other.road_alternate);
    std::mem::swap(&mut player.grid_slot, &mut other.grid_slot);
}

/// Metres between two rows of the grid, and between its two columns **[unconfirmed]**.
const ROW_GAP: f32 = 7.5;
const COLUMN_GAP: f32 = 3.5;
/// Most racers in a race, the player included: sixteen **[ours]**. The extended layout [`grid_slot`]
/// holds them in eight rows of two.
pub const MAX_RACERS: u8 = 16;

/// The grid slot `index` (0 is the front): two columns, a row behind per two cars.
pub fn grid_slot(start: &Placement, index: usize) -> Placement {
    let forward = world_heading(start.heading_deg);
    let side = Vec3::Y.cross(forward);
    let (row, column) = ((index / 2) as f32, (index % 2) as f32);
    Placement {
        position: start.position - forward * row * ROW_GAP + side * column * COLUMN_GAP,
        heading_deg: start.heading_deg,
    }
}

/// The heading of a placement as the world's spawn heading: radians from +X in render space.
pub fn spawn_heading(heading_deg: f32) -> f32 {
    let forward = world_heading(heading_deg);
    // Physics (x, y, z) is render (z, -x, y).
    (-forward.x).atan2(forward.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_has_two_columns_behind_the_start() {
        let start = Placement { position: Vec3::new(5.0, 1.0, 5.0), heading_deg: 0.0 };
        let player = grid_slot(&start, 0);
        assert_eq!(player.position, start.position);
        let beside = grid_slot(&start, 1);
        assert!((beside.position.z - 5.0).abs() < 1e-4 && (beside.position.x - 5.0).abs() > 3.0);
        let behind = grid_slot(&start, 2);
        assert!((behind.position.z - (5.0 - 7.5)).abs() < 1e-4, "{behind:?}");
        assert_eq!(behind.position.x, 5.0);
    }

    #[test]
    fn a_full_grid_of_sixteen_is_apart_and_behind_the_line() {
        let start = Placement { position: Vec3::new(5.0, 1.0, 5.0), heading_deg: 0.0 };
        let forward = world_heading(start.heading_deg);
        let slots: Vec<Vec3> = (0..usize::from(MAX_RACERS)).map(|i| grid_slot(&start, i).position).collect();
        for (i, slot) in slots.iter().enumerate().skip(1) {
            assert!((*slot - start.position).dot(forward) <= 1e-4, "racer {i} is in front of the line: {slot:?}");
        }
        for (i, a) in slots.iter().enumerate() {
            for b in &slots[i + 1..] {
                assert!(a.distance(*b) >= COLUMN_GAP - 1e-4, "{a:?} and {b:?} overlap");
            }
        }
    }

    #[test]
    fn the_spawn_heading_points_along_the_grid() {
        // Heading 0 is +z in physics, which is +x in render space: radians 0.
        assert!(spawn_heading(0.0).abs() < 1e-5);
        // Heading 90 is -x in physics, which is +y in render space.
        assert!((spawn_heading(90.0) - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
    }
}

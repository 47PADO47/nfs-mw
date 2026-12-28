//! A physical opponent uses the same reset trail and tilt test as the player.
//! See `docs/specs/vehicle-reset.md`.

use blackbox_roads::{ActiveBarrier, RoadNetwork, SegmentIndex, to_zone_space};

use super::{AiCar, Role, Vec3};
use crate::scenes::world::drive::{
    WorldGround,
    reset_trail::{self, Crumb},
};
use crate::scenes::world::drive_input::{reset_level_holds, reset_spots};
use crate::scenes::world::road::Spawn;
use crate::scenes::world::space;

/// How far above the race road the ground under it is looked for, metres.
const GROUND_ABOVE: f32 = 3.0;

impl AiCar {
    pub(in crate::scenes::world::ai::car) fn reset_hidden(&self) -> bool {
        matches!(&self.role, Role::Racer(racer) if racer.reset.blink.hidden())
    }

    pub(in crate::scenes::world::ai::car) fn check_racer_reset(
        &mut self,
        (net, index, barriers): (&RoadNetwork, &SegmentIndex, &[ActiveBarrier]),
        ground: &WorldGround<'_>,
    ) {
        let Role::Racer(racer) = &mut self.role else { return };
        if racer.human.is_some() || racer.held || self.stand_in.active {
            return;
        }
        let reset = &mut racer.reset;
        reset.blink.update(self.sim.reset_collision_active(), self.step_delta);
        let wheels = self.sim.telemetry().wheels_on_ground;
        let tilted = reset_trail::flip_runs(wheels, self.sim.up(), self.sim.ground_normal(), false);
        if !reset.flip.update(tilted, self.step_delta) {
            if wheels >= 4 {
                let nose = self.current.rotation * Vec3::X;
                reset.trail.record_ground(ground.collision, self.current.position, nose.y.atan2(nose.x), wheels);
            }
            return;
        }
        let Some(oldest) = reset.trail.oldest() else { return };
        let raw = Spawn { position: oldest.position, heading: oldest.heading };
        // In a race the car goes onto the race's own road, facing the way the race runs.
        let heading = Vec3::from(space::to_physics(Vec3::new(raw.heading.cos(), raw.heading.sin(), 0.0)));
        let crumb = Vec3::from(space::to_physics(raw.position));
        let race = racer.race_spot(net, index, crumb, heading).and_then(|(at, forward)| {
            if crosses_barrier(barriers, crumb, at) {
                return None;
            }
            let (at, facing) = (space::to_render(at.to_array()), space::to_render(forward.to_array()));
            let top = at.z.max(raw.position.z) + GROUND_ABOVE;
            let height = space::ground_below(ground.collision, at.x, at.y, top, top - 2.0 * GROUND_ABOVE - 1.0)?;
            let position = Vec3::new(at.x, at.y, height);
            reset_level_holds(position, raw.position).then_some(Spawn { position, heading: facing.y.atan2(facing.x) })
        });
        // A failed race snap keeps the original breadcrumb. An unrestricted search
        // here could place the opponent on an unrelated road or another deck.
        let routed = racer.route.is_some();
        let others = (!routed).then(|| {
            reset_spots(ground.collision, raw).map(|mut spot| {
                // The surface gives an axis. Use the direction the car was travelling along that road.
                if (spot.heading - raw.heading).cos() < 0.0 {
                    spot.heading += std::f32::consts::PI;
                }
                spot
            })
        });
        let race = routed.then_some(race.unwrap_or(raw));
        for spot in race.into_iter().chain(others.into_iter().flatten()) {
            if !self.sim.place_moving(ground, spot, 0.0) {
                continue;
            }
            self.sim.begin_reset_collision_grace();
            racer.reset.trail.reset_to(Crumb { position: spot.position, heading: spot.heading });
            racer.reset.flip.clear();
            racer.after_reset();
            self.driver.reset();
            self.controls = Default::default();
            self.previous = self.sim.pose();
            self.current = self.previous;
            self.tail_trails.clear();
            self.airborne = 0.0;
            self.idle = 0.0;
            log::info!("race: {} back on the road after a rollover", self.name);
            break;
        }
    }
}

/// A reset tests the actual move, independently of whether a road's centre line is open.
fn crosses_barrier(lines: &[ActiveBarrier], from: Vec3, to: Vec3) -> bool {
    let start = to_zone_space(from);
    let delta = to_zone_space(to) - start;
    lines.iter().any(|line| {
        let wall = line.b - line.a;
        let det = delta.perp_dot(wall);
        if det == 0.0 {
            return false;
        }
        let offset = line.a - start;
        let along = offset.perp_dot(wall) / det;
        let across = offset.perp_dot(delta) / det;
        (0.0..=1.0).contains(&along) && (0.0..=1.0).contains(&across)
    })
}

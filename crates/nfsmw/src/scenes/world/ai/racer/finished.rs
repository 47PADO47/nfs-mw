//! An opponent that has finished the race brakes to a stop past the line.
//! Spec: `docs/specs/ai-racers-route.md` section 5.

use blackbox_roads::{RandomSource, RoadNav, update_occluded_position};
use glam::Vec3;

use super::{RacerState, RacerThink, look_ahead};
use crate::scenes::world::ai::car::Ctx;
use crate::scenes::world::ai::traffic::CarState;

impl RacerState {
    /// Whether this racer has crossed the finish line (set by the race each tick).
    pub fn set_finished(&mut self, finished: bool) {
        self.finished = finished;
    }

    pub(super) fn finished(&self) -> bool {
        self.finished
    }

    /// The think of a finished racer: its cursor runs on along the road and it steers at the cursor (or round the
    /// cars ahead of it) as before, but it asks for a speed of 0, so its pedal controller brakes fully, and it never
    /// uses nitrous.
    pub(super) fn finished_think<R: RandomSource>(
        &mut self,
        ctx: &mut Ctx<'_, R>,
        nav: &mut RoadNav,
        car: &CarState,
        traffic: impl IntoIterator<Item: Into<blackbox_roads::Neighbour>>,
    ) -> RacerThink {
        let (net, rng) = (ctx.net, &mut *ctx.rng);
        self.nitrous_on = false;
        let look = look_ahead(self.governor.speed_limit);
        self.avoid_radius = look;
        let gap = nav.position.distance(car.body.position);
        if gap < look {
            nav.advance_with_lookahead(net, look - gap, Vec3::ZERO, look, rng);
        }
        let occlusion = nav.trail().and_then(|trail| {
            update_occluded_position(trail, &car.body, nav.position, nav.forward, traffic, false, nav.half_width)
        });
        let target = occlusion.map_or(nav.position, |o| o.position);
        RacerThink { target, speed: 0.0 }
    }
}

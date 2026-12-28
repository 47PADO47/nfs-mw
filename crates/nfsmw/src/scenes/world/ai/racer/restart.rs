//! The reverse manoeuvre of a stuck racer and the restart of its race action afterwards.
//! Spec: `docs/specs/ai-driver-control.md` section 7.1, `docs/specs/ai-racers-route.md` ("Getting unstuck").

use blackbox_driver::SpeedGovernor;
use blackbox_roads::{RoadNav, RoadNetwork, SegmentIndex};
use glam::Vec3;

use super::RacerState;
use crate::scenes::world::ai::traffic::CarState;

impl RacerState {
    /// The racer was found stuck and backs up: its race think pauses until [`Self::begin_action`].
    pub(in crate::scenes::world::ai) fn begin_unstuck(&mut self) {
        self.unstuck = true;
    }

    /// A reverse manoeuvre is running or has just ended without the race action restarting yet.
    pub(in crate::scenes::world::ai) fn unstucking(&self) -> bool {
        self.unstuck
    }

    /// Restarts the race action, as at its first start: the road cursor is seated again at the car in a valid lane
    /// with a fresh trail, the speed request starts from the car's own speed (never below 0), the nitrous timer is
    /// zeroed and a new search for the road ahead is due at once.
    pub(in crate::scenes::world::ai) fn begin_action(
        &mut self,
        net: &RoadNetwork,
        index: &SegmentIndex,
        nav: &mut RoadNav,
        car: &CarState,
    ) {
        self.unstuck = false;
        let speed = car.body.velocity.length().copysign(car.forward_speed);
        self.governor = SpeedGovernor::begin(speed.max(0.0));
        self.last_speed = Some(speed);
        self.nitrous_timer.seconds = 0.0;
        self.nitrous_on = false;
        self.repath = 0.0;
        self.path_state = None;
        let heading = Vec3::new(car.body.forward.x, 0.0, car.body.forward.y);
        if nav.seat_in_valid_lane(net, index, car.body.position, heading) {
            nav.enable_trail(net);
        }
    }
}

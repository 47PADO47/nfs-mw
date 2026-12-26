//! How far a traffic cursor moves sideways to get into the lane of the road it just entered.

use glam::Vec3;

use super::RoadNav;
use crate::{RoadNetwork, centre_line, lane_line, right_of};

impl RoadNav {
    /// Metres to the right (negative: to the left) that the car leaves its lane on the segment the cursor entered: a lane's
    /// width where its lane ended and it has to merge. Two things have to agree. The cursor comes in beside the start of its
    /// new lane, and on the way it moves across the road; the smaller of the two counts. So neither a bend, nor a lane that
    /// drifts with its road, nor a road that is measured from another middle line is a change of lane. Zero inside a junction.
    pub fn lane_shift(&self, net: &RoadNetwork) -> f32 {
        if net.segment(self.segment).is_decision() {
            return 0.0;
        }
        let line = self.lane_line();
        let own = lane_line(net, self.segment, self.node_ind, self.lane);
        let beside = (own.start() - line.start()).dot(right_of(own.tangent(0.0)));
        let middle = centre_line(net, self.segment, self.node_ind);
        let across = |at: Vec3, t: f32| (at - middle.position(t)).dot(right_of(middle.tangent(t)));
        let moved = across(line.end(), 1.0) - across(line.start(), 0.0);
        match beside * moved > 0.0 {
            true => beside.abs().min(moved.abs()).copysign(moved),
            false => 0.0,
        }
    }
}

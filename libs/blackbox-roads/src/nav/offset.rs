//! Optional continuous lateral geometry; indexed traffic retains its existing lane curves.
//! Spec: ai-pursuit-reinforcement-prediction.md, continuous driving offsets; ai-road-network.md (§3, §4.1), the
//! lateral offset of a racing or police cursor.

use glam::Vec3;

use super::{LaneType, NavKind, OffsetMode, RoadNav};
use crate::{RoadNetwork, SegmentIndex, centre_line, right_of, travel_profile};

impl RoadNav {
    /// Retain the physical position's lateral offset on the already selected road.
    /// This changes geometry only: segment, travel direction, progress and path stay intact.
    pub fn preserve_offset_at(&mut self, net: &RoadNetwork, position: Vec3) {
        let centre = centre_line(net, self.segment, self.node_ind);
        let side = right_of(centre.tangent(self.t));
        let offset = (position - centre.position(self.t)).dot(side);
        self.offset_mode = OffsetMode::Preserve;
        self.set_lateral_offset(net, offset);
        self.reset_trail(net);
    }

    pub(crate) fn continuous_offset(&self) -> Option<f32> {
        self.lane_offset
    }

    pub(crate) fn set_lateral_offset(&mut self, net: &RoadNetwork, offset: f32) {
        if !offset.is_finite() {
            return;
        }
        self.lane_offset = Some(offset);
        self.rebuild(net);
    }

    /// Puts the cursor on the closest segment to `position`, heading the way `heading` points, and keeps the car's
    /// lateral position there through [`RoadNav::snap_offset_at`]: a cursor seated in a valid lane. Returns whether a
    /// segment was found. Without a selectable lane the cursor stays in the nearest lane the placement chose.
    pub fn seat_in_valid_lane(
        &mut self,
        net: &RoadNetwork,
        index: &SegmentIndex,
        position: Vec3,
        heading: Vec3,
    ) -> bool {
        if !self.init_at_point(net, index, position, heading, false) {
            return false;
        }
        let _ = self.snap_offset_at(net, position);
        true
    }

    /// Select the nearest allowed lane interval, retaining the requested position inside it.
    /// Cop/racing geometry uses the heading-end profile and the connected corridor's safety inset.
    /// Returns the lateral correction, or `None` when no selectable lane exists.
    pub fn snap_offset_at(&mut self, net: &RoadNetwork, position: Vec3) -> Option<f32> {
        let centre = centre_line(net, self.segment, self.node_ind);
        let requested = (position - centre.position(self.t)).dot(right_of(centre.tangent(self.t)));
        if !requested.is_finite() {
            return None;
        }
        let (lane, offset) = self.selectable_offset(net, self.segment, self.node_ind, requested)?;
        self.lane = lane;
        self.set_lateral_offset(net, offset);
        self.offset_mode = OffsetMode::Snap;
        Some((requested - offset).abs())
    }

    /// On entering a new segment a racing cursor whose offset was seated in a valid lane snaps the carried offset
    /// again with the rule of [`RoadNav::snap_offset_at`] on the new segment, so the car's line keeps its side of the
    /// road and stays inside a lane. The caller either rebuilds the line or carries its start from the
    /// previous segment. Offsets kept with [`RoadNav::preserve_offset_at`] stay unchanged.
    pub(super) fn resnap_carried_offset(&mut self, net: &RoadNetwork) {
        let Some(carried) = self.lane_offset else { return };
        if self.kind == NavKind::Traffic
            || self.lane_type != LaneType::Racing
            || self.offset_mode == OffsetMode::Preserve
        {
            return;
        }
        let Some((lane, offset)) = self.selectable_offset(net, self.segment, self.node_ind, carried) else { return };
        self.lane = lane;
        self.lane_offset = Some(offset);
    }

    /// The nearest selectable lane to `requested` (a signed offset in the travel frame of `segment` towards
    /// `node_ind`, heading-end profile) and the offset to use there: the middle of the lane, or for racers and police
    /// the requested one within half the lane's width of its centre, then inside the connected drivable span inset by
    /// the half width plus 1.5 m.
    fn selectable_offset(
        &self,
        net: &RoadNetwork,
        segment: u16,
        node_ind: usize,
        requested: f32,
    ) -> Option<(usize, f32)> {
        let profile = travel_profile(net, segment, node_ind, true);
        let selectable = self.lane_type.selectable_mask();
        let nearest = |first: usize| {
            (first..profile.zones.len()).filter(|&i| profile.zones[i].in_mask(selectable)).min_by(|&a, &b| {
                (profile.signed_offset(a) - requested).abs().total_cmp(&(profile.signed_offset(b) - requested).abs())
            })
        };
        let own_side = match self.lane_type.uses_both_sides() {
            true => None,
            false => nearest(usize::from(profile.middle)),
        };
        let lane = own_side.or_else(|| nearest(0))?;
        let offset = profile.signed_offset(lane);
        if !self.lane_type.keeps_place_in_lane() {
            return Some((lane, offset));
        }
        let half = profile.zones[lane].width * 0.5;
        let candidate = requested.clamp(offset - half, offset + half);
        let mask = self.lane_type.drivable_mask();
        let (mut left, mut right) = (lane, lane);
        while left > 0 && profile.zones[left - 1].in_mask(mask) {
            left -= 1;
        }
        while right + 1 < profile.zones.len() && profile.zones[right + 1].in_mask(mask) {
            right += 1;
        }
        let margin = self.half_width + 1.5;
        let low = profile.signed_offset(left) - profile.zones[left].width * 0.5 + margin;
        let high = profile.signed_offset(right) + profile.zones[right].width * 0.5 - margin;
        let offset = match low <= high {
            true => candidate.clamp(low, high),
            false => (low + high) * 0.5,
        };
        Some((lane, offset))
    }
}

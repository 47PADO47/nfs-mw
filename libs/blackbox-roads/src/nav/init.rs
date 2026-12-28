//! Placing a navigator on the graph.
//! Spec: `docs/specs/ai-road-network.md` (§3).

use glam::Vec3;

use super::traffic_lanes::{forward_traffic_lanes, pick_lane};
use super::{LaneType, NavKind, OffsetMode, RandomSource, RoadNav};
use crate::{PathType, RoadNetwork, SegmentFilter, SegmentIndex, closest_segment, flags, travel_profile};

/// The default half width of a car.
const DEFAULT_HALF_WIDTH: f32 = 1.0;

impl RoadNav {
    /// A navigator that is not on the graph yet.
    pub fn new(kind: NavKind, lane_type: LaneType, filter: SegmentFilter) -> Self {
        Self {
            kind,
            lane_type,
            filter,
            segment: 0,
            node_ind: 1,
            t: 0.0,
            lane: 0,
            lane_offset: None,
            offset_mode: OffsetMode::Preserve,
            dead_end: false,
            half_width: DEFAULT_HALF_WIDTH,
            position: Vec3::ZERO,
            forward: Vec3::Z,
            curvature: 0.0,
            line: crate::Bezier::line(Vec3::ZERO, Vec3::Z),
            bound_starts: None,
            trail: None,
            path: Vec::new(),
            path_type: PathType::None,
            goal: None,
            planned: None,
        }
    }

    /// Look ahead from the nearest road without excluding a restricted origin or weighting by
    /// heading. Carry the starting offset up to the first join, then fit each new far endpoint
    /// to a selectable racing lane. See ai-pursuit-roadblocks.md section 2.1.
    pub fn from_road_position(net: &RoadNetwork, index: &SegmentIndex, position: Vec3, heading: Vec3) -> Option<Self> {
        Self::direction_at(net, index, position, heading, 0.0, true)
    }

    /// Walk back from a race marker. The heading matters at crossings, and there is no
    /// clearance inset on the line. See ai-racers-route.md section 3.
    pub fn from_grid_position(net: &RoadNetwork, index: &SegmentIndex, position: Vec3, heading: Vec3) -> Option<Self> {
        Self::direction_at(net, index, position, heading, 1.0, false)
    }

    fn direction_at(
        net: &RoadNetwork,
        index: &SegmentIndex,
        position: Vec3,
        heading: Vec3,
        direction_weight: f32,
        trail: bool,
    ) -> Option<Self> {
        let found = crate::locate::locate_with(
            net,
            index,
            position,
            heading,
            direction_weight,
            |_| true,
            crate::locate::car_projection,
        )?;
        let mut nav = Self::new(NavKind::Direction, LaneType::Racing, SegmentFilter::default());
        nav.init_at_segment(net, found.segment, found.t, position, heading, false);
        // The zero-offset line can already bend away from the centre to clear a road edge.
        nav.lane_offset = Some(0.0);
        nav.offset_mode = OffsetMode::Join;
        if trail {
            nav.enable_trail(net);
        } else {
            nav.rebuild(net);
        }
        // Keep the slope of the sampled unit tangent in the lateral projection.
        let right = Vec3::new(nav.forward.z, 0.0, -nav.forward.x);
        nav.set_lateral_offset(net, (position - nav.position).dot(right));
        nav.reset_trail(net);
        Some(nav)
    }

    /// A traffic navigator: traffic lanes only, on segments traffic may use.
    pub fn traffic() -> Self {
        Self::new(NavKind::Traffic, LaneType::Traffic, SegmentFilter { traffic: true, ..SegmentFilter::default() })
    }

    /// Puts the cursor on `segment` heading to `node_ind`, in `lane` (an index of the travel-frame
    /// profile) at progress `t`.
    pub fn place(&mut self, net: &RoadNetwork, segment: u16, node_ind: usize, lane: usize, t: f32) {
        self.segment = segment;
        self.node_ind = node_ind;
        self.lane = lane;
        self.lane_offset = None;
        self.offset_mode = OffsetMode::Preserve;
        self.t = t.clamp(0.0, 1.0);
        self.dead_end = false;
        self.planned = None;
        self.rebuild(net);
    }

    /// Puts the cursor on the closest segment to `position`, heading the way `heading` points, in the
    /// nearest lane (the centre lane when `force_centre_lane`). Returns whether a segment was found.
    pub fn init_at_point(
        &mut self,
        net: &RoadNetwork,
        index: &SegmentIndex,
        position: Vec3,
        heading: Vec3,
        force_centre_lane: bool,
    ) -> bool {
        let Some(hit) = closest_segment(net, index, position, heading, 1.0, self.filter) else {
            return false;
        };
        self.init_at_segment(net, hit.segment, hit.t, position, heading, force_centre_lane);
        true
    }

    /// Like [`RoadNav::init_at_point`] on a given segment at stored-direction parameter `t`.
    pub fn init_at_segment(
        &mut self,
        net: &RoadNetwork,
        segment: u16,
        t: f32,
        position: Vec3,
        heading: Vec3,
        force_centre_lane: bool,
    ) {
        let stored = crate::centre_line(net, segment, 1);
        let forward = stored.tangent(t).try_normalize().unwrap_or(Vec3::Z);
        let node_ind = match heading.dot(forward) >= 0.0 {
            true => 1,
            false => 0,
        };
        let t_travel = match node_ind {
            1 => t,
            _ => 1.0 - t,
        };
        let offset = match force_centre_lane {
            true => 0.0,
            false => {
                (position - stored.position(t)).dot(crate::right_of(forward)) * if node_ind == 1 { 1.0 } else { -1.0 }
            }
        };
        let lane = self.nearest_lane(net, segment, node_ind, t_travel, offset);
        self.place(net, segment, node_ind, lane, t_travel);
    }

    /// The lane whose offset at `t` is closest to `offset`: the traffic lanes for a traffic cursor,
    /// every drivable zone otherwise.
    fn nearest_lane(&self, net: &RoadNetwork, segment: u16, node_ind: usize, t: f32, offset: f32) -> usize {
        let (from, to) = (travel_profile(net, segment, node_ind, false), travel_profile(net, segment, node_ind, true));
        let candidates: Vec<usize> = match self.kind {
            NavKind::Traffic => forward_traffic_lanes(&to),
            NavKind::Direction | NavKind::Path => {
                let mask = self.lane_type.drivable_mask();
                (0..to.zones.len()).filter(|&i| to.zones[i].in_mask(mask)).collect()
            }
        };
        let at = |lane: usize| {
            let (a, b) = (from.zones.len().checked_sub(1), to.zones.len().checked_sub(1));
            let (Some(a), Some(b)) = (a, b) else { return 0.0 };
            from.signed_offset(lane.min(a)) * (1.0 - t) + to.signed_offset(lane.min(b)) * t
        };
        candidates
            .into_iter()
            .min_by(|&x, &y| (at(x) - offset).abs().total_cmp(&(at(y) - offset).abs()))
            .unwrap_or_else(|| pick_lane(&to, 0, false))
    }

    /// Puts the cursor in traffic lane number `nth` (from the centre) of `segment`, heading the way the
    /// lane runs: lanes right of the profile's middle zone run in the stored direction, the others
    /// against it; one-way segments always run in the stored direction.
    pub fn init_in_lane(&mut self, net: &RoadNetwork, segment: u16, stored_lane: usize, t: f32) {
        let seg = net.segment(segment);
        let stored = net.profile_at(segment, seg.nodes[0]);
        let forward_lane = stored_lane >= usize::from(stored.middle);
        let node_ind = match seg.is_one_way() || forward_lane {
            true => 1,
            false => 0,
        };
        let lane = match node_ind {
            1 => stored_lane,
            _ => stored.zones.len() - 1 - stored_lane,
        };
        self.place(net, segment, node_ind, lane, t);
    }

    /// One lane per possible draw. Excess ordinals repeat the outer lane on asymmetric roads.
    pub fn spawn_lanes(net: &RoadNetwork, segment: u16, node_ind: crate::NodeInd) -> Vec<usize> {
        let seg = net.segment(segment);
        if seg.is_decision() || seg.has(flags::NO_TRAFFIC) || (seg.is_one_way() && node_ind == 0) {
            return Vec::new();
        }
        let end = travel_profile(net, segment, node_ind, true);
        let count = end.traffic_count(true);
        let mut lanes = forward_traffic_lanes(&end);
        let fallback = lanes.last().copied().unwrap_or(usize::from(end.middle));
        lanes.resize(count, fallback);
        lanes
    }

    /// Whether a traffic car may be spawned where the cursor is: the segment is a plain road where traffic
    /// is allowed, not a one-way entered against its direction, and has a traffic lane in the direction of
    /// travel. When it can, the cursor becomes a traffic cursor in a random one of those lanes.
    pub fn can_traffic_spawn(&mut self, net: &RoadNetwork, rng: &mut impl RandomSource) -> bool {
        let lanes = Self::spawn_lanes(net, self.segment, self.node_ind);
        if lanes.is_empty() {
            return false;
        }
        let lane = lanes[rng.index(lanes.len())];
        *self = Self { kind: NavKind::Traffic, lane_type: LaneType::Traffic, ..self.clone() };
        self.filter = SegmentFilter { traffic: true, ..SegmentFilter::default() };
        // An immediate change uses the arrival lane's physical offset at both
        // ends. The same index may describe a different zone at the start.
        self.lane = lane;
        self.dead_end = false;
        let offset = travel_profile(net, self.segment, self.node_ind, true).signed_offset(lane);
        self.line = crate::lane::lane_line_at_offsets(net, self.segment, self.node_ind, offset, offset);
        self.lane_offset = None;
        self.offset_mode = OffsetMode::Preserve;
        self.bound_starts = None;
        self.evaluate();
        true
    }

    /// Whether traffic may use the segment the cursor is on.
    pub fn on_legal_road(&self, net: &RoadNetwork) -> bool {
        !net.segment(self.segment).has(flags::NO_TRAFFIC)
    }

    /// Rebuilds the lane line, then evaluates the cursor on it.
    pub(super) fn rebuild(&mut self, net: &RoadNetwork) {
        self.line = self.drive_line(net);
        self.bound_starts = None;
        self.evaluate();
    }

    /// Carry the old lane and corridor ends instead of snapping the new start sideways.
    pub(super) fn continue_from_end(&mut self, net: &RoadNetwork, start: Vec3, bound_starts: Option<[Vec3; 2]>) {
        self.line = match self.kind {
            NavKind::Traffic => {
                crate::lane::lane_line_from_start(net, self.segment, self.node_ind, self.lane, 0.0, start)
            }
            _ => crate::lane::lane_line_from_endpoints(
                net,
                self.segment,
                self.node_ind,
                start,
                self.drive_line(net).end(),
            ),
        };
        self.bound_starts = bound_starts;
        self.evaluate();
    }

    pub(super) fn evaluate(&mut self) {
        self.position = self.line.position(self.t);
        self.forward = self.line.tangent(self.t).try_normalize().unwrap_or(self.forward);
        self.curvature = self.line.curvature_xz(self.t);
    }
}

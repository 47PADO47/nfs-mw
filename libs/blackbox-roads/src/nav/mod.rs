//! The road navigator: a cursor on the road graph that moves along a lane.
//! Spec: `docs/specs/ai-road-network.md` (§2–§4).

mod advance;
mod ahead;
mod cookies;
mod direction;
mod init;
mod lane_shift;
mod lane_type;
mod next;
mod offset;
mod path_nav;
mod random;
mod state;
mod traffic_lanes;

use glam::Vec3;

use crate::{Bezier, NodeInd, PathType, SegmentFilter, Trail};

pub use ahead::{Turn, TurnSide};
pub use lane_type::LaneType;
pub use random::{RandomSource, SplitMix};
pub use traffic_lanes::{forward_traffic_lanes, lane_from_curb, nth_from_centre, pick_lane, rightmost_entrance};

/// How the cursor chooses the segment after the one it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavKind {
    /// Follow the lane graph like a driver; never turns around.
    Traffic,
    /// Go where a target vector points; turns around at dead ends.
    Direction,
    /// Follow a list of segments found by the path finder, then fall back to direction mode.
    Path,
}

/// What happens to a continuous offset at the next segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OffsetMode {
    Preserve,
    Snap,
    Join,
}

/// A cursor on one lane of one segment, heading towards one of its nodes.
#[derive(Debug, Clone)]
pub struct RoadNav {
    pub kind: NavKind,
    pub lane_type: LaneType,
    pub filter: SegmentFilter,
    pub segment: u16,
    /// The end the cursor heads to: `1` is the stored direction.
    pub node_ind: NodeInd,
    /// Progress along the segment in the travel direction, 0…1.
    pub t: f32,
    /// Index of the lane in the travel-frame profile.
    pub lane: usize,
    /// Continuous travel-frame offset for callers that do not drive indexed lanes.
    lane_offset: Option<f32>,
    offset_mode: OffsetMode,
    /// Set when the cursor could not leave its segment (a traffic cursor stops there).
    pub dead_end: bool,
    /// Half the car's width in metres.
    pub half_width: f32,
    pub position: Vec3,
    /// Unit direction of travel at the cursor.
    pub forward: Vec3,
    /// Planar curvature at the cursor, positive when turning right.
    pub curvature: f32,
    line: Bezier,
    /// Corridor endpoints carried across a continuous join, when the cursor has a trail.
    bound_starts: Option<[Vec3; 2]>,
    /// The look-ahead trail, when the car steers by one.
    trail: Option<Trail>,
    /// The remaining segments of a path nav, current segment first after each accepted edge.
    pub path: Vec<u16>,
    /// Whom the path was found for.
    pub path_type: PathType,
    /// Where the path ends: the goal segment and the stored-direction parameter.
    pub goal: Option<(u16, f32)>,
    /// The exit [`RoadNav::turn_ahead`] chose for a junction the cursor has not reached yet.
    planned: Option<ahead::Planned>,
}

impl RoadNav {
    /// The lane line the cursor is on.
    pub fn lane_line(&self) -> &Bezier {
        &self.line
    }
}

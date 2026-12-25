//! The types a car is set up with: its role, the world it thinks in, and how it begins.

use blackbox_roads::{Body, RoadNetwork, SegmentIndex};

use super::super::manners::Lights;
use super::cop::CopState;
use super::racer::RacerState;
use super::traffic::Cruise;

/// What a car is for.
pub enum Role {
    Traffic,
    /// A cop chasing the player.
    Cop(Box<CopState>),
    /// A racer in a race (`ai/racer.rs`).
    Racer(Box<RacerState>),
}

/// The world a car thinks in.
pub struct Ctx<'a, R> {
    pub net: &'a RoadNetwork,
    pub index: &'a SegmentIndex,
    pub rng: &'a mut R,
    /// Every computer-driven car (a semi with its trailer hitched is one long body), with whether it is a cop,
    /// and which of them is this car; the trailers that came loose follow after the cars.
    pub bodies: &'a [(Body, bool)],
    /// The avoidance radius each of `bodies` advertises (`AiCar::avoid_radius`); a missing entry has the default.
    pub radii: &'a [f32],
    pub me: usize,
    pub player: Option<Body>,
    /// Where each car's cop goes instead of the player this think, by car index (`None`: the player).
    pub aims: &'a [Option<glam::Vec3>],
    /// Whether each car holds a formation slot this step, by car index (a missing entry: no slot).
    pub slotted: &'a [bool],
    /// The junctions, when the traffic lights or the indicators are on.
    pub lights: Option<Lights<'a>>,
}

/// How a new car begins: when its first think comes and how fast it rolls.
#[derive(Debug, Clone, Copy)]
pub struct Start {
    /// Physics steps added to the car's clock so the thinks of different cars fall on different steps.
    pub stagger: u32,
    pub speed: f32,
    /// The speeds it cruises at.
    pub cruise: Cruise,
    /// A patrol cop: a cop car driving like traffic.
    pub patrol: bool,
}

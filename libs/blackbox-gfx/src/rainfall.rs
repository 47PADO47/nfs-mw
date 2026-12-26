//! Falling rain that a renderer draws drop by drop (`docs/rain.md`).
use glam::{DVec3, Vec3};

/// Drops fall in this many groups, each with a velocity of its own.
pub const RAIN_GROUPS: usize = 8;

/// The rain of one frame. A drop has a place in the world: the camera moves through the rain and never takes it along.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rainfall {
    /// How hard it rains, 0 to 1.
    pub amount: f32,
    /// How fast each group moves over the ground, metres a second.
    pub velocities: [Vec3; RAIN_GROUPS],
    /// How far each group has moved since the start, in metres.
    pub moved: [DVec3; RAIN_GROUPS],
    /// How fast the camera moves, metres a second. It only makes the streaks longer and tilts them.
    pub camera_velocity: Vec3,
    /// How far the gusts have blown, in metres.
    pub gusts: DVec3,
    /// The time splashes go by, in seconds.
    pub seconds: f64,
    /// The light in the air, as the scene's colours.
    pub light: Vec3,
    /// The colour of the air at the horizon, which distant rain takes on by day.
    pub haze: Vec3,
    /// 0 by day, 1 at night.
    pub night: f32,
    /// The height of the road around the player.
    pub ground: f32,
}

//! What a viewer scene is, and the cameras scenes share. The window, loop and renderer belong to
//! [`crate::app`]; input arrives as actions ([`crate::input`]).

pub mod camera;
mod race_report;
mod static_hash;
mod vehicle;
pub use race_report::{
    MILESTONE_LINES, MilestoneLine, MilestoneStatus, PhotoKind, PhotoMoment, PhotoReport, PursuitPage, PursuitReport,
    RaceAnswer, RaceReport, ReportLap, ReportRacer, RewardLine, RewardsReport, TrialResult, photo_picture,
};
pub use static_hash::StaticHash;
pub use vehicle::VehicleScene;

pub(crate) mod indoors;
mod scene;
pub use scene::Scene;

mod fullscreen;
pub use fullscreen::{Clip, Fit, Fullscreen};

mod environment;
pub use environment::{Environment, SunMode};

mod readouts;
pub use readouts::{CameraReadout, HandlingFeed, HandlingMakers, PlayerCar, WorldInfo};

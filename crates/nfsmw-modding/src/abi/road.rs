//! Open-road driver commands and telemetry. See docs/modding/road-runs.md.
use super::{BbName, BbVec3};
use blackbox_modding::abi::BbStatus;
use core::ffi::c_void;

/// Commands for a single free-roam driver owned by the caller.
pub mod order {
    pub const SPAWN: u32 = 1;
    pub const CRUISE: u32 = 2;
    pub const START: u32 = 3;
    pub const CLEAR: u32 = 4;
    pub const FINISH: u32 = 5;
    pub const DISPLAY: u32 = 6;
}

/// A successful FINISH is consumed once. FAILED includes unavailable routes and save errors.
pub mod phase {
    pub const BLOCKED: u32 = 0;
    pub const READY: u32 = 1;
    pub const LOADING: u32 = 2;
    pub const CRUISING: u32 = 3;
    pub const RUNNING: u32 = 4;
    pub const SAVED: u32 = 5;
    pub const FAILED: u32 = 6;
    pub const BUSY: u32 = 7;
    pub const DEPARTING: u32 = 8;
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadOrder {
    pub size: u32,
    pub action: u32,
    pub car: BbName,
    pub offset: f32,
    pub skill: f32,
    pub speed: f32,
    /// 0 automatic, 1 off, 2 on.
    pub lights: u32,
    pub title: BbName,
    pub line: BbName,
    pub meters: f32,
    pub cash: u32,
    pub heat: f32,
    /// Zero for stock, 1..=8 select repeatable aftermarket combinations.
    pub style: u32,
    /// Match the race equipment to the player's ratings with this minimum.
    pub performance: f32,
    /// Idle visibility range for a direction-aware racer marker. Zero disables the marker.
    pub marker_radius: f32,
    /// Fractions of normal career catch-up and slowdown, set on START and DISPLAY.
    pub catch_up: f32,
    pub ease_off: f32,
    /// START can prefer routes outside two circles (render x, y, radius in meters). Zero disables a circle.
    pub avoid: [[f32; 3]; 2],
    /// START adds this much skill on top of catch-up, ramping in over five seconds.
    pub base_boost: f32,
    /// START excludes directed road segments [id, mask]. Bits 0 and 1
    /// block travel toward the corresponding end of the segment.
    pub blocked: [[u16; 2]; 3],
    /// START: seconds without forward progress before a hidden recovery, or zero to disable.
    pub recovery_delay: f32,
    /// START commits to the loss amount. FINISH repeats it only for a loss.
    pub stake: u32,
    pub extra_avoid: [f32; 3],
    pub turn_penalty: f32,
    /// START opts into a three-second rolling countdown. Zero keeps an instant start.
    pub countdown: f32,
}

impl RoadOrder {
    pub const fn new(action: u32) -> Self {
        Self {
            size: size_of::<Self>() as u32,
            action,
            car: BbName::EMPTY,
            offset: 0.,
            skill: 0.,
            speed: 0.,
            lights: 0,
            title: BbName::EMPTY,
            line: BbName::EMPTY,
            meters: 0.,
            cash: 0,
            heat: 0.,
            style: 0,
            performance: 0.,
            marker_radius: 0.,
            catch_up: 0.,
            ease_off: 0.,
            avoid: [[0.; 3]; 2],
            base_boost: 0.,
            blocked: [[0; 2]; 3],
            recovery_delay: 0.,
            stake: 0,
            extra_avoid: [0.; 3],
            turn_penalty: 0.,
            countdown: 0.,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadState {
    pub size: u32,
    pub phase: u32,
    pub dt: f32,
    pub speed: f32,
    pub career: u32,
    pub heat: f32,
    pub position: BbVec3,
    pub gap: f32,
    pub accepted: u32,
    pub length: f32,
    pub progress: [f32; 2],
    pub deviation: [f32; 2],
    /// 0 neither, 1 player, 2 AI.
    pub crossed: u32,
    /// Signed separation along the player's forward axis. Positive is ahead.
    pub ahead: f32,
    /// Bit 0 player, bit 1 rival. Near the route but on another road level.
    pub wrong_level: u32,
    pub stage: u32,
    pub balance: u32,
    /// 4 while matching pace, 3..0 during the countdown, zero from GO.
    pub countdown: f32,
}

impl Default for RoadState {
    fn default() -> Self {
        Self {
            size: size_of::<Self>() as u32,
            phase: phase::BLOCKED,
            dt: 0.,
            speed: 0.,
            career: 0,
            heat: 0.,
            position: BbVec3::from_array([0.; 3]),
            gap: 0.,
            accepted: 0,
            length: 0.,
            progress: [0.; 2],
            deviation: [0.; 2],
            crossed: 0,
            ahead: 0.,
            wrong_level: 0,
            stage: 0,
            balance: 0,
            countdown: 0.,
        }
    }
}

pub type RoadStateFn = unsafe extern "C" fn(*mut c_void, *mut RoadState) -> BbStatus;
pub type RoadOrderFn = unsafe extern "C" fn(*mut c_void, *const RoadOrder) -> BbStatus;

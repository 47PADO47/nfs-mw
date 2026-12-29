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
        }
    }
}

pub type RoadStateFn = unsafe extern "C" fn(*mut c_void, *mut RoadState) -> BbStatus;
pub type RoadOrderFn = unsafe extern "C" fn(*mut c_void, *const RoadOrder) -> BbStatus;

//! The part of AMD's FidelityFX API that Ray Regeneration needs for one signal of indirect diffuse light
//! (`ffx_denoiser.h`, version 1.2.1).
use std::ffi::c_void;

use super::api::{Header, Resource, Size};

/// The effect, as the version query names it.
pub(super) const EFFECT: u64 = 0x0005_0000;
pub(super) const CREATE: u64 = EFFECT | 0x01;
pub(super) const DISPATCH: u64 = EFFECT | 0x41;
pub(super) const DISPATCH_INDIRECT_DIFFUSE: u64 = EFFECT | 0x47;
pub(super) const VERSION: u32 = (1 << 22) | (2 << 12) | 1;
pub(super) const SIGNAL_INDIRECT_DIFFUSE: u32 = 1 << 4;
pub(super) const DISPATCH_RESET: u32 = 1 << 0;
pub(super) const FORMAT_R8G8B8A8_UNORM: u32 = 10;

#[repr(C)]
pub(super) struct Create {
    pub(super) header: Header,
    pub(super) version: u32,
    pub(super) max_render: Size,
    pub(super) signals: u32,
    pub(super) checkerboard_signals: u32,
    pub(super) flags: u32,
}

#[repr(C)]
pub(super) struct Signal {
    pub(super) header: Header,
    pub(super) input: Resource,
    pub(super) output: Resource,
    pub(super) checkerboard_origin: u32,
}

#[repr(C)]
pub(super) struct Dispatch {
    pub(super) header: Header,
    pub(super) command_list: *mut c_void,
    pub(super) linear_depth: Resource,
    pub(super) motion_vectors: Resource,
    pub(super) normals: Resource,
    pub(super) specular_albedo: Resource,
    pub(super) diffuse_albedo: Resource,
    pub(super) motion_vector_scale: [f32; 3],
    /// In pixels of the render size.
    pub(super) jitter_offsets: [f32; 2],
    /// Last frame's camera position minus this frame's.
    pub(super) camera_position_delta: [f32; 3],
    /// World to view and view to clip, for row vectors stored row by row: the memory of a column-major matrix.
    pub(super) view: [f32; 16],
    pub(super) projection: [f32; 16],
    pub(super) linear_depth_bounds: [f32; 2],
    pub(super) render_size: Size,
    pub(super) frame_index: u32,
    pub(super) flags: u32,
}

// The sizes of the C structures.
const _: () = assert!(size_of::<Resource>() == 48);
const _: () = assert!(size_of::<Create>() == 40);
const _: () = assert!(size_of::<Signal>() == 120);
const _: () = assert!(size_of::<Dispatch>() == 448);

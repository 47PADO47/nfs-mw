// This file is part of the FidelityFX SDK.
//
// Copyright (C) 2026 Advanced Micro Devices, Inc.
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files(the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and /or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions :
//
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
// THE SOFTWARE.
//

//! The part of AMD's FidelityFX API (FSR SDK 2.4.0, MIT headers) that the upscaler needs: `ffx_api.h`,
//! `ffx_upscale.h` and `dx12/ffx_api_dx12.h`. AMD's signed DLLs are loaded at run time from the folder of the
//! program, or from the folder the launcher downloaded them to, and are not part of this repository.
use std::ffi::{c_char, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
use windows::core::Interface;
use windows::core::{PCWSTR, s};

const LOADER: &str = "amd_fidelityfx_loader_dx12.dll";
/// The launcher names the folder of its download here, for the game it starts.
const FOLDER: &str = "FIDELITYFX_PLUGIN_DIR";

/// A loader next to the program wins over a downloaded one.
fn locate() -> Result<PathBuf, String> {
    let beside = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name(LOADER);
    if beside.is_file() {
        return Ok(beside);
    }
    std::env::var_os(FOLDER)
        .map(|folder| PathBuf::from(folder).join(LOADER))
        .filter(|path| path.is_absolute() && path.is_file())
        .ok_or_else(|| format!("{LOADER} is neither next to the program nor in {FOLDER}"))
}

pub(super) const CREATE_UPSCALE: u64 = 0x0001_0000;
pub(super) const DISPATCH_UPSCALE: u64 = 0x0001_0001;
pub(super) const CREATE_UPSCALE_VERSION: u64 = 0x0001_000b;
pub(super) const CREATE_BACKEND_DX12: u64 = 0x2;
const QUERY_VERSIONS: u64 = 4;
const QUERY_PROVIDER_VERSION: u64 = 6;
/// `FFX_UPSCALER_VERSION` of the headers: 4.1.2.
pub(super) const UPSCALER_VERSION: u32 = (4 << 22) | (1 << 12) | 2;

pub(super) const HDR: u32 = 1 << 0;
pub(super) const DEPTH_INVERTED: u32 = 1 << 3;
pub(super) const DEPTH_INFINITE: u32 = 1 << 4;
pub(super) const AUTO_EXPOSURE: u32 = 1 << 5;
pub(super) const NON_LINEAR: u32 = 1 << 8;
/// For the dispatch: the colours are encoded as sRGB is.
pub(super) const NON_LINEAR_SRGB: u32 = 1 << 1;

pub(super) const FORMAT_R16G16B16A16_FLOAT: u32 = 4;
pub(super) const FORMAT_R16G16_FLOAT: u32 = 18;
pub(super) const FORMAT_R32_FLOAT: u32 = 28;
pub(super) const USAGE_READ_ONLY: u32 = 0;
pub(super) const USAGE_UAV: u32 = 1 << 1;
pub(super) const USAGE_DEPTH: u32 = 1 << 2;
pub(super) const STATE_UNORDERED_ACCESS: u32 = 1 << 1;
pub(super) const STATE_PIXEL_COMPUTE_READ: u32 = (1 << 3) | (1 << 2);
const RESOURCE_TEXTURE2D: u32 = 2;

#[repr(C)]
pub(super) struct Header {
    pub(super) kind: u64,
    pub(super) next: *mut Header,
}

impl Header {
    pub(super) fn new(kind: u64) -> Self {
        Self { kind, next: std::ptr::null_mut() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Size {
    pub(super) width: u32,
    pub(super) height: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Resource {
    resource: *mut c_void,
    kind: u32,
    format: u32,
    width: u32,
    height: u32,
    depth: u32,
    mip_count: u32,
    flags: u32,
    usage: u32,
    state: u32,
}

impl Resource {
    pub(super) const NONE: Self = Self {
        resource: std::ptr::null_mut(),
        kind: 0,
        format: 0,
        width: 0,
        height: 0,
        depth: 0,
        mip_count: 0,
        flags: 0,
        usage: 0,
        state: 0,
    };

    pub(super) fn texture(resource: *mut c_void, size: (u32, u32), format: u32, usage: u32, state: u32) -> Self {
        Self {
            resource,
            kind: RESOURCE_TEXTURE2D,
            format,
            width: size.0,
            height: size.1,
            depth: 1,
            mip_count: 1,
            flags: 0,
            usage,
            state,
        }
    }
}

#[repr(C)]
pub(super) struct CreateUpscale {
    pub(super) header: Header,
    pub(super) flags: u32,
    pub(super) max_render: Size,
    pub(super) max_upscale: Size,
    pub(super) message: Option<unsafe extern "C" fn(u32, *const u16)>,
}

#[repr(C)]
pub(super) struct CreateBackendDx12 {
    pub(super) header: Header,
    pub(super) device: *mut c_void,
}

#[repr(C)]
pub(super) struct CreateVersion {
    pub(super) header: Header,
    pub(super) version: u32,
}

#[repr(C)]
pub(super) struct DispatchUpscale {
    pub(super) header: Header,
    pub(super) command_list: *mut c_void,
    pub(super) color: Resource,
    pub(super) depth: Resource,
    pub(super) motion_vectors: Resource,
    pub(super) exposure: Resource,
    pub(super) reactive: Resource,
    pub(super) transparency_and_composition: Resource,
    pub(super) output: Resource,
    pub(super) jitter_offset: [f32; 2],
    pub(super) motion_vector_scale: [f32; 2],
    pub(super) render_size: Size,
    pub(super) upscale_size: Size,
    pub(super) enable_sharpening: bool,
    pub(super) sharpness: f32,
    pub(super) frame_time_delta: f32,
    pub(super) pre_exposure: f32,
    pub(super) reset: bool,
    pub(super) camera_near: f32,
    pub(super) camera_far: f32,
    pub(super) camera_fov_y: f32,
    pub(super) view_space_to_meters: f32,
    pub(super) flags: u32,
}

/// `ffxQueryDescGetVersions`.
#[repr(C)]
struct Versions {
    header: Header,
    create_type: u64,
    device: *mut c_void,
    count: *mut u64,
    ids: *mut u64,
    names: *mut *const c_char,
}

#[repr(C)]
struct ProviderVersion {
    header: Header,
    id: u64,
    name: *const c_char,
}

pub(super) type Context = *mut c_void;
type Create = unsafe extern "C" fn(*mut Context, *mut Header, *const c_void) -> u32;
type Destroy = unsafe extern "C" fn(*mut Context, *const c_void) -> u32;
type Query = unsafe extern "C" fn(*mut Context, *mut Header) -> u32;
type Dispatch = unsafe extern "C" fn(*mut Context, *const Header) -> u32;

/// The entry points of AMD's loader. The library stays loaded until the process ends.
#[derive(Clone, Copy)]
pub(super) struct Entry {
    pub(super) create: Create,
    pub(super) destroy: Destroy,
    query: Query,
    pub(super) dispatch: Dispatch,
}

impl Entry {
    pub(super) fn load() -> Result<Self, String> {
        let path = locate()?;
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: a terminated absolute path; the altered search path finds the upscaler DLL next to the loader.
        let module = unsafe { LoadLibraryExW(PCWSTR(wide.as_ptr()), None, LOAD_WITH_ALTERED_SEARCH_PATH) }
            .map_err(|e| format!("{LOADER}: {e}"))?;
        // SAFETY: the names and signatures are those of `ffx_api.h`.
        unsafe {
            let symbol = |name| GetProcAddress(module, name).ok_or_else(|| format!("{LOADER} lacks an entry point"));
            Ok(Self {
                create: std::mem::transmute::<unsafe extern "system" fn() -> isize, Create>(symbol(s!(
                    "ffxCreateContext"
                ))?),
                destroy: std::mem::transmute::<unsafe extern "system" fn() -> isize, Destroy>(symbol(s!(
                    "ffxDestroyContext"
                ))?),
                query: std::mem::transmute::<unsafe extern "system" fn() -> isize, Query>(symbol(s!("ffxQuery"))?),
                dispatch: std::mem::transmute::<unsafe extern "system" fn() -> isize, Dispatch>(symbol(s!(
                    "ffxDispatch"
                ))?),
            })
        }
    }

    /// Whether the upscalers these DLLs have for `device` include a version 4.
    pub(super) fn has_fsr4(&self, device: &wgpu::Device) -> bool {
        self.versions(device, CREATE_UPSCALE).iter().any(|name| name.starts_with("4."))
    }

    /// The versions these DLLs have for `device` of the effect that `create_type` makes.
    pub(super) fn versions(&self, device: &wgpu::Device, create_type: u64) -> Vec<String> {
        // SAFETY: the raw device is borrowed only for the duration of the call.
        let Some(hal) = (unsafe { device.as_hal::<wgpu::hal::api::Dx12>() }) else { return Vec::new() };
        let mut names = [std::ptr::null::<c_char>(); 16];
        let mut count = names.len() as u64;
        let mut query = Versions {
            header: Header::new(QUERY_VERSIONS),
            create_type,
            device: hal.raw_device().as_raw(),
            count: &mut count,
            ids: std::ptr::null_mut(),
            names: names.as_mut_ptr(),
        };
        // SAFETY: no context is needed for this query; the arrays hold as many entries as `count` says.
        if unsafe { (self.query)(std::ptr::null_mut(), &mut query.header) } != 0 {
            return Vec::new();
        }
        let named = names.iter().take(count as usize).filter(|name| !name.is_null());
        // SAFETY: the loader returns terminated static strings.
        named.map(|&name| unsafe { std::ffi::CStr::from_ptr(name) }.to_string_lossy().into_owned()).collect()
    }

    /// The version of the upscaler behind `context`, such as "4.1.2". The driver may replace the DLL's own.
    pub(super) fn provider(&self, context: &mut Context) -> Option<String> {
        let mut query = ProviderVersion { header: Header::new(QUERY_PROVIDER_VERSION), id: 0, name: std::ptr::null() };
        // SAFETY: a live context and a query structure of the matching type.
        let result = unsafe { (self.query)(context, &mut query.header) };
        if result != 0 || query.name.is_null() {
            return None;
        }
        // SAFETY: the provider returns a terminated static string.
        Some(unsafe { std::ffi::CStr::from_ptr(query.name) }.to_string_lossy().into_owned())
    }
}

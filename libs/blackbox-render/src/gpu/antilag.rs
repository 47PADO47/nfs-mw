//! AMD Anti-Lag 2 under Direct3D 12: the driver holds the CPU back just before input is read, so that the frame is not
//! queued behind others. There is no DLL to ship: the interface is in the Radeon driver.
//!
//! The declarations follow `ffx_antilag2_dx12.h` of the Anti-Lag 2.0 SDK v2.0.0a:
//! <https://github.com/GPUOpen-LibrariesAndSDKs/AntiLag2-SDK>
//!
// This file is part of the Anti-Lag 2.0 SDK.
//
// Copyright (c) 2024 Advanced Micro Devices, Inc. All rights reserved.
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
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
#![allow(unsafe_code, reason = "a COM interface of the Radeon driver, reached through its own export")]

use std::ffi::c_void;
use std::ptr::{NonNull, null, null_mut};

use windows::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
use windows::core::{GUID, HRESULT, Interface, s};

/// The PCI vendor of AMD.
const AMD: u32 = 0x1002;
const IID: GUID = GUID::from_u128(0x44085fbe_e839_40c5_bf38_0ebc5ab4d0a6);
const ON: u32 = 1;
const OFF: u32 = 2;

type CreateInterface = unsafe extern "C" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;

/// `IAmdExtAntiLagApi`: `IUnknown` and one method.
#[repr(C)]
struct Vtable {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    update: unsafe extern "system" fn(*mut c_void, *const c_void) -> HRESULT,
}

/// `APIData_v1`.
#[repr(C)]
struct Mode {
    size: u32,
    version: u32,
    mode: u32,
    control: *const u8,
    control_length: u32,
    max_fps: u32,
}

const _: () = assert!(size_of::<Mode>() == 32);

pub(super) struct AntiLag {
    api: NonNull<c_void>,
    pub(super) on: bool,
    /// The interface has to be released before the device goes.
    _device: wgpu::Device,
}

impl AntiLag {
    /// The driver's interface, on a Radeon under Direct3D 12 whose driver has it. It starts switched off.
    pub(super) fn new(adapter: &wgpu::AdapterInfo, device: &wgpu::Device) -> Option<Self> {
        if adapter.backend != wgpu::Backend::Dx12 || adapter.vendor != AMD {
            return None;
        }
        // SAFETY: the driver DLL is loaded already when the device is a Radeon's; its export is only looked up.
        let create =
            unsafe { GetProcAddress(GetModuleHandleA(s!("amdxc64.dll")).ok()?, s!("AmdExtD3DCreateInterface"))? };
        // SAFETY: the signature is the one of the SDK header.
        let create = unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, CreateInterface>(create) };
        // SAFETY: the raw device is borrowed only for the duration of the calls.
        let hal = unsafe { device.as_hal::<wgpu::hal::api::Dx12>() }?;
        let mut api = null_mut();
        // SAFETY: a live device, the interface's own ID and a place for the pointer.
        let result = unsafe { create(hal.raw_device().as_raw(), &IID, &mut api) };
        let api = NonNull::new(api).filter(|_| result.is_ok())?;
        let anti_lag = Self { api, on: false, _device: device.clone() };
        anti_lag.set(false).then_some(anti_lag)
    }

    fn vtable(&self) -> &Vtable {
        // SAFETY: a COM object starts with a pointer to its method table, which lives as long as the object.
        unsafe { &**self.api.as_ptr().cast::<*const Vtable>() }
    }

    fn call(&self, data: *const c_void) -> bool {
        // SAFETY: a live interface; `data` is null or a structure that carries its own size and version.
        unsafe { (self.vtable().update)(self.api.as_ptr(), data) }.is_ok()
    }

    fn set(&self, on: bool) -> bool {
        let mode = Mode {
            size: size_of::<Mode>() as u32,
            version: 1,
            mode: if on { ON } else { OFF },
            control: null(),
            control_length: 0,
            max_fps: 0,
        };
        self.call((&raw const mode).cast())
    }

    /// Once a frame, before input is read. Anti-Lag takes the setting that Reflex has on an NVIDIA card. The wait is the
    /// driver's; the frame limit stays the game's.
    pub(super) fn frame(&mut self, settings: blackbox_gfx::LatencySettings) {
        let on = settings.gameplay && settings.reflex != blackbox_gfx::ReflexMode::Off;
        if on != self.on && self.set(on) {
            self.on = on;
        }
        if self.on {
            self.call(null());
        }
    }
}

impl Drop for AntiLag {
    fn drop(&mut self) {
        // SAFETY: the reference taken when the interface was made.
        unsafe { (self.vtable().release)(self.api.as_ptr()) };
    }
}

#[cfg(test)]
mod tests {
    use blackbox_gfx::{LatencySettings, ReflexMode};

    use crate::gpu::test_support;
    use crate::{Backend, Renderer, RendererOptions};

    #[test]
    #[ignore = "needs a Radeon whose driver has Anti-Lag 2, and DX12"]
    fn the_driver_takes_the_setting_and_only_during_play() {
        let _gpu = test_support::serial();
        let options = RendererOptions { backend: Backend::Dx12, ..Default::default() };
        let mut renderer = Renderer::headless((16, 16), options).unwrap();
        let Some(anti_lag) = &mut renderer.anti_lag else { return eprintln!("skipping: no Anti-Lag 2 here") };
        let play = LatencySettings { reflex: ReflexMode::On, gameplay: true, ..Default::default() };
        anti_lag.frame(play);
        assert!(anti_lag.on, "the driver refused");
        assert!(anti_lag.call(std::ptr::null()), "the wait failed");
        anti_lag.frame(LatencySettings { gameplay: false, ..play });
        assert!(!anti_lag.on, "a menu does not wait");
        anti_lag.frame(LatencySettings { reflex: ReflexMode::Off, ..play });
        assert!(!anti_lag.on);
    }
}

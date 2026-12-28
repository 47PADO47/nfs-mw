//! Local machine details, only when the player opens a report. No process or network calls.
#![allow(unsafe_code, reason = "Read-only DXGI adapter and Windows memory queries")]
use game_install::{RegistryValue, registry_string};
use windows::{
    Win32::{
        Graphics::Dxgi::{CreateDXGIFactory1, IDXGIDevice, IDXGIFactory1},
        System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
    },
    core::Interface,
};

use super::{Hardware, Private};

pub(super) fn read(private: &Private) -> Hardware {
    let build = registry_string(&RegistryValue {
        key: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        value: "CurrentBuildNumber",
    })
    .and_then(|n| n.parse::<u32>().ok());
    let os = match build {
        Some(n @ 22000..) => format!("Windows 11 (build {n})"),
        Some(n @ 10240..) => format!("Windows 10 (build {n})"),
        Some(n) => format!("Windows (build {n})"),
        None => "Windows".into(),
    };
    let cpu = registry_string(&RegistryValue {
        key: r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        value: "ProcessorNameString",
    })
    .unwrap_or_default();
    let mut memory = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: the initialized length matches the writable structure passed here.
    let ram = match unsafe { GlobalMemoryStatusEx(&mut memory) } {
        Ok(()) => format!("{:.1} GiB", memory.ullTotalPhys as f64 / 1073741824.0),
        Err(_) => "Unknown".into(),
    };
    Hardware { os, cpu: private.model(&cpu), ram, gpu: adapters(private) }
}

fn adapters(private: &Private) -> Vec<String> {
    // SAFETY: the factory and adapters own their COM references for each query.
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return Vec::new() };
    let mut found = Vec::new();
    for index in 0..64 {
        // SAFETY: a failed enumeration ends the loop. The descriptor is returned by value.
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(index) }) else { break };
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else { continue };
        if desc.Flags & 2 != 0 {
            continue;
        }
        let end = desc.Description.iter().position(|&n| n == 0).unwrap_or(desc.Description.len());
        let name = private.model(&String::from_utf16_lossy(&desc.Description[..end]));
        // SAFETY: DXGI uses this interface ID for the user-mode driver version.
        let driver = match unsafe { adapter.CheckInterfaceSupport(&IDXGIDevice::IID) } {
            Ok(bits) => [48, 32, 16, 0].map(|shift| ((bits >> shift) as u16).to_string()).join("."),
            Err(_) => "unknown".into(),
        };
        found.push(format!("{name} (driver {driver})"));
    }
    found
}

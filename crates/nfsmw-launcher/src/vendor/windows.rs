//! Adapter discovery and the extra publisher check on the pinned DLLs.
#![allow(unsafe_code, reason = "DXGI enumeration and Windows Authenticode verification")]
use super::{Adapter, Kit};
use anyhow::{Result, ensure};
use std::path::Path;
use windows::{
    Win32::{
        Foundation::HWND,
        Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ERROR_NOT_FOUND, IDXGIFactory1},
        Security::{
            Cryptography::{CERT_NAME_SIMPLE_DISPLAY_TYPE, CertGetNameStringW},
            WinTrust::*,
        },
    },
    core::HSTRING,
};

pub(super) fn detect() -> Adapter {
    // SAFETY: the factory and adapter interfaces own their COM references.
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return Adapter::Unknown };
    let mut cards = Vec::new();
    let mut failed = false;
    for index in 0..64 {
        // SAFETY: DXGI reports the end with DXGI_ERROR_NOT_FOUND.
        let adapter = match unsafe { factory.EnumAdapters1(index) } {
            Ok(adapter) => adapter,
            Err(e) if e.code() == DXGI_ERROR_NOT_FOUND && !failed => return super::kind(&cards),
            Err(_) => return Adapter::Unknown,
        };
        // SAFETY: the adapter remains live while its descriptor is copied.
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
            failed = true;
            continue;
        };
        if desc.Flags & 2 != 0 {
            continue;
        }
        let end = desc.Description.iter().position(|&n| n == 0).unwrap_or(desc.Description.len());
        let name = String::from_utf16_lossy(&desc.Description[..end]);
        cards.push((desc.VendorId, name, desc.DedicatedVideoMemory));
        if super::kind(&cards) == Adapter::Rtx {
            return Adapter::Rtx;
        }
    }
    Adapter::Unknown
}

pub(super) fn signature(kit: Kit, path: &Path) -> Result<()> {
    let filename = HSTRING::from(path.as_os_str());
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: windows::core::PCWSTR(filename.as_ptr()),
        ..Default::default()
    };
    let mut trust = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
        ..Default::default()
    };
    let mut policy = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let data = std::ptr::from_mut(&mut trust).cast();
    // SAFETY: filename, file info and trust live through both calls. Provider
    // pointers belong to the verified state and are used only before CLOSE.
    let valid = unsafe {
        let status = WinVerifyTrust(HWND::default(), &mut policy, data);
        let publisher = match kit {
            Kit::Nvidia => "NVIDIA Corporation",
            Kit::DirectX => "Microsoft Corporation",
            Kit::Amd => "Advanced Micro Devices",
        };
        let matches = status == 0 && signer(&trust).as_deref() == Some(publisher);
        trust.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(HWND::default(), &mut policy, std::ptr::from_mut(&mut trust).cast());
        matches
    };
    ensure!(valid, "The publisher signature could not be verified.");
    Ok(())
}

unsafe fn signer(trust: &WINTRUST_DATA) -> Option<String> {
    // SAFETY: caller holds an open, verified Authenticode state. Inspect only
    // the first signer's leaf certificate and copy the name before returning.
    unsafe {
        let provider = WTHelperProvDataFromStateData(trust.hWVTStateData);
        if provider.is_null() {
            return None;
        }
        let signer = WTHelperGetProvSignerFromChain(provider, 0, false, 0).as_ref()?;
        if signer.csCertChain == 0 {
            return None;
        }
        let cert = signer.pasCertChain.as_ref()?.pCert;
        if cert.is_null() {
            return None;
        }
        let mut name = [0u16; 256];
        let count = CertGetNameStringW(cert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, Some(&mut name)) as usize;
        String::from_utf16(name.get(..count.checked_sub(1)?)?).ok()
    }
}

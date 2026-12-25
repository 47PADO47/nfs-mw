//! Direct3D 12 needs Microsoft's DirectX Shader Compiler (`dxcompiler.dll`) beside the game.
//!
//! Without it wgpu hands the shaders to the compiler that is part of Windows (`d3dcompiler_47.dll`). Its
//! optimiser calls itself without end on the scene shader (`fs_opaque`): a stack of 1 GiB overflows like one of 2 MiB,
//! at every optimisation level, and that ends the process. Unoptimised, that one shader takes 14 seconds. So a window
//! is never opened on Direct3D 12 without the newer compiler: Vulkan takes its place.

use crate::{Backend, RenderError};

const NEEDED: &str = "Direct3D 12 needs dxcompiler.dll and dxil.dll beside the game";

/// Whether the shader compiler can be loaded, looked up by name as wgpu does.
#[cfg(windows)]
#[allow(unsafe_code)]
pub(super) fn installed() -> bool {
    use windows::Win32::System::LibraryLoader::LoadLibraryW;
    static FOUND: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    // SAFETY: loading Microsoft's compiler runs only its own start-up code. It stays loaded for wgpu to use.
    *FOUND.get_or_init(|| unsafe { LoadLibraryW(windows::core::w!("dxcompiler.dll")) }.is_ok())
}

/// Only Windows has Direct3D 12; elsewhere there is nothing to miss.
#[cfg(not(windows))]
pub(super) fn installed() -> bool {
    true
}

/// The backend to open a window on instead of `requested`, and its APIs. `compiler` is asked only when it matters,
/// so a Vulkan session does not load it.
pub(super) fn choose(requested: Backend, compiler: impl FnOnce() -> bool) -> (Backend, wgpu::Backends) {
    let backends = super::init::wgpu_backends(requested);
    if !backends.contains(wgpu::Backends::DX12) || compiler() {
        return (requested, backends);
    }
    match requested {
        Backend::Dx12 => (Backend::Vulkan, wgpu::Backends::VULKAN),
        other => (other, backends - wgpu::Backends::DX12),
    }
}

/// Say that Vulkan is used instead of the Direct3D 12 the player asked for.
pub(super) fn report_fallback() {
    log::warn!("{NEEDED}. They are missing, so the game uses Vulkan instead.");
}

/// What to tell the player when Vulkan did not work either.
pub(super) fn explain(error: RenderError) -> RenderError {
    let detail = format!("{NEEDED}. They are missing, and Vulkan did not work either: {error}");
    RenderError::NoAdapter { backend: Backend::Dx12, detail }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_opens_on_direct3d_12_only_with_its_shader_compiler() {
        for backend in [Backend::Auto, Backend::Vulkan, Backend::Dx12, Backend::Gl] {
            let wanted = super::super::init::wgpu_backends(backend);
            assert_eq!(choose(backend, || true), (backend, wanted));
            let (_, backends) = choose(backend, || false);
            assert!(!backends.is_empty() && !backends.contains(wgpu::Backends::DX12));
        }
        assert_eq!(choose(Backend::Dx12, || false), (Backend::Vulkan, wgpu::Backends::VULKAN));
        assert_eq!(choose(Backend::Auto, || false).0, Backend::Auto);
    }

    #[test]
    fn the_error_names_the_missing_files() {
        let error = RenderError::NoAdapter { backend: Backend::Vulkan, detail: "no driver".into() };
        let text = explain(error).to_string();
        assert!(text.contains("dxcompiler.dll") && text.contains("no driver"), "{text}");
    }
}

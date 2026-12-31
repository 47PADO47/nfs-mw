//! The shader modules of the ray traced reflections.

/// Radeon's PCI vendor id.
const AMD: u32 = 0x1002;

/// The module of a reflection pass (`ray_reflection.wgsl`).
///
/// On a Radeon under Vulkan it is made without the guards naga puts into every loop: with them, AMD's proprietary
/// compiler (26.12.1) gave pipelines that lost the device at the first draw, with path tracing off too.
#[allow(unsafe_code)]
pub(super) fn module(device: &wgpu::Device, descriptor: wgpu::ShaderModuleDescriptor<'_>) -> wgpu::ShaderModule {
    let adapter = device.adapter_info();
    if adapter.vendor != AMD || adapter.backend != wgpu::Backend::Vulkan {
        return device.create_shader_module(descriptor);
    }
    let mut checks = wgpu::ShaderRuntimeChecks::checked();
    checks.force_loop_bounding = false;
    // SAFETY: only loop bounding is off, so every loop of these shaders has to end. They are the renderer's own: the
    // loops count to a constant or to the lights in use, clear one bit of a light mask each turn, or step a ray query.
    unsafe { device.create_shader_module_trusted(descriptor, checks) }
}

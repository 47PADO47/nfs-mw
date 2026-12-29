#[cfg(windows)]
use super::*;

/// DX12 follows the same rule as Vulkan: ray queries where the GPU has them and somebody asked.
#[cfg(windows)]
#[test]
#[ignore = "requires DX12"]
fn dx12_has_ray_queries_only_when_they_are_asked_for() {
    let _gpu = super::super::test_support::serial();
    let renderer =
        Renderer::headless((17, 13), crate::RendererOptions { backend: crate::Backend::Dx12, ..Default::default() })
            .unwrap();
    let asked = ["BLACKBOX_RT_REFLECTIONS", "BLACKBOX_RT_SHADOWS"]
        .iter()
        .any(|name| std::env::var(name).is_ok_and(|value| value == "1"));
    let rays = asked && renderer.adapter.features().contains(FEATURES);
    assert_eq!(renderer.ray_reflections.is_some(), rays);
    assert_eq!(renderer.device.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY), rays);
}

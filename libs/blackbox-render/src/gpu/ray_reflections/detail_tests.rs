//! The slots show the textures themselves, and copies only of those without levels.
use super::*;
use crate::gpu::test_support;

const LEVELS: u32 = 10;

fn source(device: &wgpu::Device, levels: u32) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("detail test"),
        size: wgpu::Extent3d { width: 512, height: 256, depth_or_array_layers: 1 },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    texture.create_view(&Default::default())
}

#[test]
#[ignore = "needs a Vulkan ray query GPU"]
fn a_texture_with_levels_is_shown_itself_and_one_without_gets_them() {
    let _serial = test_support::serial();
    let Some(renderer) = test_support::headless((16, 16)) else { return };
    let (device, queue) = (&renderer.device, &renderer.queue);
    assert!(device.features().contains(super::super::FEATURES), "run with BLACKBOX_RT_REFLECTIONS=1");
    let mut detail = Detail::new(device, Resampler::new(device), 3);
    assert!(detail.group(device).is_some(), "a new array is bound once");
    assert!(detail.group(device).is_none());
    let mut encoder = device.create_command_encoder(&Default::default());
    let (whole, flat) = (source(device, LEVELS), source(device, 1));
    let shown = detail.slot(device, &mut encoder, 1, &whole).expect("a free slot");
    assert!(detail.views[shown as usize] == whole && detail.bytes() == 0, "no copy");
    let copied = detail.slot(device, &mut encoder, 2, &flat).expect("a free slot");
    let copy = detail.views[copied as usize].texture().clone();
    assert_eq!((copy.width(), copy.mip_level_count()), (512, LEVELS));
    assert!(detail.bytes() > 0 && detail.group(device).is_some());

    // The texture moved: its slot follows. The flat one has a new picture: its copy is drawn again in place.
    let moved = source(device, LEVELS - 1);
    detail.outdate(1);
    detail.outdate(2);
    detail.refresh(device, &mut encoder, &HashMap::from([(1, moved.clone()), (2, flat)]));
    assert!(detail.views[shown as usize] == moved);
    assert!(*detail.views[copied as usize].texture() == copy);
    queue.submit([encoder.finish()]);

    detail.retain(&HashSet::from([2]));
    assert!(detail.views[shown as usize] == detail.white, "a slot lets go of its texture");
    assert_eq!((detail.len(), detail.capacity()), (1, 384));
}

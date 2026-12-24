//! A texture changes its number of levels under the same handle and keeps the pictures of the levels it had.
use super::*;
use crate::gpu::test_support;
use blackbox_gfx::{PixelFormat, TextureDesc};

#[test]
fn the_levels_two_sizes_share_are_found() {
    assert_eq!(shared_levels([256, 1024, 9], [1024, 4096]), Some((0, 2, 11)), "two finer levels come in front");
    assert_eq!(shared_levels([1024, 4096, 11], [256, 1024]), Some((2, 0, 9)), "and go again");
    assert_eq!(shared_levels([64, 64, 7], [64, 64]), Some((0, 0, 7)));
    assert_eq!(shared_levels([64, 64, 7], [128, 64]), None, "another shape");
    assert_eq!(shared_levels([256, 256, 1], [64, 64]), None, "no level is left");
}

/// The bytes of a BC1 level, every byte `value`.
fn level(side: u32, value: u8) -> Vec<u8> {
    vec![value; (side.div_ceil(4) * side.div_ceil(4) * 8) as usize]
}

/// The first eight bytes of a level of the texture behind `handle`.
fn block(renderer: &Renderer, handle: TextureHandle, mip_level: u32) -> Vec<u8> {
    let texture = renderer.texture_views[&handle.raw()].texture();
    let buffer = renderer.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("resize test"),
        size: 256,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = renderer.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256), rows_per_image: None },
        },
        wgpu::Extent3d { width: 4, height: 4, depth_or_array_layers: 1 },
    );
    renderer.queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    renderer.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    buffer.slice(..8).get_mapped_range().unwrap().to_vec()
}

#[test]
#[ignore = "needs a GPU"]
fn a_texture_grows_and_shrinks_under_its_handle() {
    let _serial = test_support::serial();
    let Some(mut renderer) = test_support::headless((16, 16)) else { return };
    let mips: Vec<Vec<u8>> = [64, 32, 16, 8, 4].iter().zip(3..).map(|(&side, value)| level(side, value)).collect();
    let mips = mips.iter().map(Vec::as_slice).collect();
    let desc = TextureDesc { label: "coarse", width: 64, height: 64, format: PixelFormat::Bc1, mips };
    let handle = renderer.create_texture(&desc);
    let before = renderer.textures.len();

    let grown = renderer.begin_texture_resize(handle, [256, 256]).expect("levels of one picture");
    assert!(renderer.write_texture_rows(grown, 0, 0, &level(256, 1)));
    let half = level(128, 2);
    assert!(renderer.write_texture_rows(grown, 1, 0, &half[..half.len() / 2]));
    assert!(renderer.write_texture_rows(grown, 1, 64, &half[half.len() / 2..]));
    assert!(!renderer.write_texture_rows(grown, 1, 68, &half[half.len() / 2..]), "past the end");
    assert!(renderer.finish_texture_resize(handle, grown));
    assert_eq!(renderer.textures.len(), before, "the working handle is gone");
    let size = renderer.texture_views[&handle.raw()].texture().size();
    assert_eq!((size.width, size.height), (256, 256));
    for (mip, value) in (1..=7).enumerate() {
        assert_eq!(block(&renderer, handle, mip as u32), [value; 8], "level {mip}");
    }

    let shrunk = renderer.begin_texture_resize(handle, [64, 64]).expect("levels of one picture");
    assert!(renderer.finish_texture_resize(handle, shrunk));
    let texture = renderer.texture_views[&handle.raw()].texture().clone();
    assert_eq!((texture.width(), texture.mip_level_count()), (64, 5));
    assert_eq!(block(&renderer, handle, 0), [3; 8]);
    assert!(renderer.begin_texture_resize(handle, [100, 64]).is_none(), "another shape");
}

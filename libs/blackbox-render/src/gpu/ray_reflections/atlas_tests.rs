//! A layer follows the picture of its texture.
use super::*;
use blackbox_gpu_passes::test_support::{Gpu, serial};
#[test]
#[ignore = "requires a GPU"]
fn an_outdated_layer_takes_the_new_picture_in_its_place() {
    let _serial = serial();
    let gpu = Gpu::new(wgpu::Backends::VULKAN);
    let source = gpu.target(16);
    let fill = |pixel: [u8; 4]| {
        gpu.queue.write_texture(
            source.as_image_copy(),
            &pixel.repeat(256),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(64), rows_per_image: Some(16) },
            source.size(),
        );
    };
    let views = HashMap::from([(7, source.create_view(&Default::default()))]);
    let mut atlas = Atlas::sized(&gpu.device, 16, 2);
    // The layer holds a picture after the next `repaint`; it is read back through a second atlas, whose sampling copies it.
    let shown = |atlas: &Atlas| {
        let layer = atlas.texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_array_layer: atlas.layers[&7],
            array_layer_count: Some(1),
            ..Default::default()
        });
        let target = gpu.target(16);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &atlas.resampler.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&layer) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&atlas.resampler.sampler) },
            ],
        });
        let view = target.create_view(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: Default::default(),
                })],
                ..Default::default()
            });
            pass.set_pipeline(&atlas.resampler.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.finish(encoder, &target)[..4].to_vec()
    };
    let repaint = |atlas: &mut Atlas| {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        atlas.repaint(&gpu.device, &mut encoder, &views);
        gpu.queue.submit([encoder.finish()]);
    };
    fill([255, 0, 0, 255]);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    let layer = atlas.layer(&gpu.device, &mut encoder, 7, &views[&7]);
    gpu.queue.submit([encoder.finish()]);
    fill([0, 255, 0, 255]);
    repaint(&mut atlas);
    assert_eq!(shown(&atlas), [255, 0, 0, 255], "only an outdated layer is made again");
    atlas.outdate(7);
    atlas.outdate(8);
    repaint(&mut atlas);
    assert_eq!(shown(&atlas), [0, 255, 0, 255]);
    assert_eq!(layer, Some(atlas.layers[&7]));
    assert!(atlas.outdated.is_empty() && atlas.len() == 1);
}

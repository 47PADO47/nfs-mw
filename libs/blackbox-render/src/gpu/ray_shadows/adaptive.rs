//! Two-pass tracing: a half-resolution scout finds the shadow edges, then a full-resolution pass spends the full ray
//! count on those alone (`fs_scout` and `fs_refine` in `ray_shadow.wgsl`).
use super::{Groups, filter};
use crate::gpu::surface::targets::Targets;

pub(super) struct Adaptive {
    scout: wgpu::RenderPipeline,
    refine: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    /// The scout's visibility and receiver planes, for the full size they were made for.
    cells: Option<((u32, u32), [wgpu::TextureView; 2])>,
    groups: Groups<4>,
}

/// What both passes bind besides the scout's own targets.
pub(super) struct Inputs<'a> {
    pub params: &'a wgpu::Buffer,
    /// The RT scene with its detail textures, and the parameters with depth and normals.
    pub scene: &'a [wgpu::BindGroup; 2],
    pub receivers: &'a wgpu::BindGroup,
    pub targets: &'a Targets,
}

impl Adaptive {
    /// `make` builds a trace pipeline for an entry point, with an own layout of group 1 when given.
    pub fn new(
        device: &wgpu::Device,
        shared: &[wgpu::BindGroupLayoutEntry],
        make: impl Fn(&str, Option<&wgpu::BindGroupLayout>) -> wgpu::RenderPipeline,
    ) -> Self {
        let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let mut entries = shared.to_vec();
        entries.push(texture(3, wgpu::TextureSampleType::Float { filterable: false }));
        entries.push(texture(4, wgpu::TextureSampleType::Uint));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("RT sun shadow edges"),
            entries: &entries,
        });
        Self {
            scout: make("fs_scout", None),
            refine: make("fs_refine", Some(&layout)),
            layout,
            cells: None,
            groups: Groups::default(),
        }
    }

    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        inputs: &Inputs<'_>,
        output: [&wgpu::TextureView; 2],
    ) {
        let size = inputs.targets.size;
        if self.cells.as_ref().is_none_or(|(of, _)| *of != size) {
            let half = (size.0.div_ceil(2), size.1.div_ceil(2));
            self.cells = Some((size, [filter::raw(device, half), filter::surface(device, half)]));
        }
        let Some((_, cells)) = &self.cells else { return };
        let mut pass = begin(encoder, "RT sun shadow scout", [&cells[0], &cells[1]]);
        pass.set_pipeline(&self.scout);
        pass.set_bind_group(0, &inputs.scene[0], &[]);
        pass.set_bind_group(2, &inputs.scene[1], &[]);
        pass.set_bind_group(1, inputs.receivers, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        let (depth, normals) = (&inputs.targets.depth, &inputs.targets.normals);
        let layout = &self.layout;
        let group = self.groups.get([depth, normals, &cells[0], &cells[1]], || {
            let view =
                |binding, view| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) };
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("RT sun shadow edges"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: inputs.params.as_entire_binding() },
                    view(1, depth),
                    view(2, normals),
                    view(3, &cells[0]),
                    view(4, &cells[1]),
                ],
            })
        });
        let mut pass = begin(encoder, "RT sun shadow edges", output);
        pass.set_pipeline(&self.refine);
        pass.set_bind_group(0, &inputs.scene[0], &[]);
        pass.set_bind_group(2, &inputs.scene[1], &[]);
        pass.set_bind_group(1, group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// A trace pass; its cleared state is "lit, not covered by rays".
pub(super) fn begin<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    label: &str,
    views: impl IntoIterator<Item = &'a wgpu::TextureView>,
) -> wgpu::RenderPass<'a> {
    let attachments: Vec<_> = views
        .into_iter()
        .map(|view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 }),
                    store: wgpu::StoreOp::Store,
                },
            })
        })
        .collect();
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &attachments,
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

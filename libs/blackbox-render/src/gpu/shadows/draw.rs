//! One material-identical raster path for uncached, static and dynamic casters.
use super::{Shadows, casts};
use crate::gpu::Renderer;
use blackbox_gfx::{BlendMode, DrawRange, ExperimentStats, Instance, Shading};
use std::ops::Range;

/// Which draws of the casters a call records.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    All,
    Opaque,
    Cutout,
}

impl Part {
    /// Whether a draw with this blend and shading casts a shadow and belongs to the part.
    fn takes(self, blend: BlendMode, shading: Shading) -> bool {
        let cutout = blend == BlendMode::AlphaTest;
        let wanted = match self {
            Self::All => true,
            Self::Opaque => !cutout,
            Self::Cutout => cutout,
        };
        wanted && casts(blend, shading)
    }
}

/// Neighbouring index ranges of one mesh that the same pipeline and texture draw.
#[derive(Default)]
struct Run {
    indices: Range<u32>,
    base_vertex: i32,
}

impl Run {
    /// Take in `draw` if the run is empty or ends where `draw` starts.
    fn extend(&mut self, draw: &DrawRange) -> bool {
        let indices = draw.first_index..draw.first_index + draw.index_count;
        if self.indices.is_empty() {
            *self = Self { indices, base_vertex: draw.base_vertex };
            return true;
        }
        if self.indices.end != indices.start || self.base_vertex != draw.base_vertex {
            return false;
        }
        self.indices.end = indices.end;
        true
    }

    /// Record the run, if any, and start an empty one.
    fn record(&mut self, pass: &mut wgpu::RenderPass<'_>, instances: &Range<u32>, stats: &mut ExperimentStats) {
        let indices = std::mem::take(&mut self.indices);
        if indices.is_empty() {
            return;
        }
        pass.draw_indexed(indices, self.base_vertex, instances.clone());
        stats.shadow_draws += 1;
        stats.shadow_instances += instances.len() as u32;
    }
}

impl Shadows {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_selected(
        &self,
        renderer: &Renderer,
        encoder: &mut wgpu::CommandEncoder,
        cascade: usize,
        target: &wgpu::TextureView,
        size: f32,
        (load, part, area): (wgpu::LoadOp<f32>, Part, Option<[u32; 4]>),
        buffer: &wgpu::Buffer,
        selected: &[usize],
        casters: &[Instance],
        stats: &mut ExperimentStats,
    ) {
        let settings = renderer.experiments;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("spatial sun cascade"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: target,
                depth_ops: Some(wgpu::Operations { load, store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        pass.set_viewport(0.0, 0.0, size, size, 0.0, 1.0);
        let [x, y, width, height] = area.unwrap_or([0, 0, size as u32, size as u32]);
        pass.set_scissor_rect(x, y, width, height);
        pass.set_bind_group(0, &self.groups[cascade], &[]);
        if let Some(instances) = renderer.draw_list.store.bind_group().filter(|_| self.store) {
            pass.set_bind_group(2, instances, &[]);
        }
        pass.set_vertex_buffer(1, buffer.slice(..));
        let mut bound_pipeline: Option<&wgpu::RenderPipeline> = None;
        let mut bound_texture: Option<&wgpu::BindGroup> = None;
        let mut first = 0;
        while first < selected.len() {
            let mesh_handle = casters[selected[first]].mesh;
            let end = first + selected[first..].iter().take_while(|&&index| casters[index].mesh == mesh_handle).count();
            let mesh = renderer.meshes.get(mesh_handle.raw()).expect("selected resident mesh");
            if !mesh.draws.iter().any(|draw| part.takes(draw.blend, draw.shading)) {
                first = end;
                continue;
            }
            pass.set_vertex_buffer(0, mesh.geometry.vertices());
            pass.set_index_buffer(mesh.geometry.indices(), wgpu::IndexFormat::Uint16);
            let instances = first as u32..end as u32;
            // Draws that differ only in what depth ignores, such as the panels of a car, are recorded as one.
            let mut run = Run::default();
            for draw in &mesh.draws {
                if !part.takes(draw.blend, draw.shading) {
                    continue;
                }
                let pipeline = match draw.blend {
                    BlendMode::AlphaTest
                        if settings.original_world_materials
                            && matches!(draw.shading, Shading::WorldNormal(handle)
                                if renderer.normal.as_ref().is_some_and(|n| n.reflective_material(handle))) =>
                    {
                        &self.opaque
                    }
                    BlendMode::AlphaTest
                        if settings.original_world_materials
                            && matches!(draw.shading, Shading::Tree | Shading::WorldWindow(_)) =>
                    {
                        &self.tree_cutout
                    }
                    BlendMode::AlphaTest
                        if settings.original_world_materials && draw.shading == Shading::WorldPrelit =>
                    {
                        &self.prelit_cutout
                    }
                    BlendMode::AlphaTest
                        if matches!(
                            draw.shading,
                            Shading::World
                                | Shading::WorldFoliage
                                | Shading::WorldDistant
                                | Shading::WorldNoFog
                                | Shading::WorldPrelit
                        ) =>
                    {
                        &self.world_cutout
                    }
                    BlendMode::AlphaTest => &self.cutout,
                    _ => &self.opaque,
                };
                if bound_pipeline.is_none_or(|bound| !std::ptr::eq(bound, pipeline)) {
                    run.record(&mut pass, &instances, stats);
                    pass.set_pipeline(pipeline);
                    bound_pipeline = Some(pipeline);
                }
                // All pipelines share the same explicit layout. Opaque depth needs a
                // valid group in slot 1, but never samples it. Keep the last cutout
                // texture bound across opaque draws rather than rebinding each albedo.
                if bound_texture.is_none() || !std::ptr::eq(pipeline, &self.opaque) {
                    let slot = draw.texture.map(|t| renderer.redirects.resolve(t.raw()));
                    let texture = slot.and_then(|s| renderer.textures.get(s)).or(renderer.textures.get(0));
                    let Some(texture) = texture else { continue };
                    if bound_texture.is_none_or(|bound| !std::ptr::eq(bound, texture)) {
                        run.record(&mut pass, &instances, stats);
                        pass.set_bind_group(1, texture, &[]);
                        bound_texture = Some(texture);
                    }
                }
                if !run.extend(draw) {
                    run.record(&mut pass, &instances, stats);
                    run.extend(draw);
                }
            }
            run.record(&mut pass, &instances, stats);
            first = end;
        }
    }
}

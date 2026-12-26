//! Per-shot depth of field before the interface. Retain the pipeline between
//! shots, leaving the pass out of the frame plan whenever no interval is set.
use super::filter::{Blend, Draw, Filter, Params};
use super::{PassContext, PassIo, PostPass};
use blackbox_gfx::{DepthOfField, FocusFilter};

pub(super) const NAME: &str = "scene depth of field";

fn source() -> String {
    blackbox_gpu_passes::depth_filter_source(include_str!("../../shaders/depth_of_field.wgsl"))
}

pub(super) struct Pass {
    filter: Filter,
    range: Option<DepthOfField>,
}

impl Pass {
    pub(super) fn new(device: &wgpu::Device, cache: Option<&wgpu::PipelineCache>) -> Self {
        let filter = Filter::with_depth(device, NAME, &source()).with_pipeline_cache(cache.cloned());
        Self { filter, range: None }
    }
}

impl PostPass for Pass {
    fn name(&self) -> &'static str {
        NAME
    }

    fn active(&self) -> bool {
        self.range.is_some()
    }

    fn set_focus(&mut self, settings: FocusFilter) {
        self.range = settings.sanitized().depth_of_field;
    }

    fn encode(&mut self, ctx: &PassContext<'_>, io: &PassIo<'_>, encoder: &mut wgpu::CommandEncoder) {
        let Some(range) = self.range else { return };
        let width = (range.far - range.near).max(0.00001);
        let params = Params { a: [range.near, range.far, range.clip, (20.0 * width).recip()], b: [0.0; 4] };
        self.filter.set_params(ctx.queue, &params);
        self.filter.draw(
            ctx.device,
            encoder,
            &Draw {
                entry: "fs_main",
                src: io.input,
                src2: &ctx.scene.depth_view,
                target: io.output,
                format: io.output_format,
                blend: Blend::Replace,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn scene_depth_shader_validates() {
        use wgpu::naga::{front::wgsl, valid};
        let source = super::source();
        let module = wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::default())
            .validate(&module)
            .expect("valid depth filter");
    }
}

//! Meter the ungraded scene and apply the correction to the reconstructed image.
use super::filter::{Blend, Draw, Filter, Params, filter_source};
use super::{PassContext, PassIo, PostPass};
use blackbox_gfx::settings::post::AutoExposure;
use std::time::Instant;

#[derive(Default)]
pub(in crate::gpu) struct Flash {
    hold_meter: bool,
    stops: f32,
}

impl super::PostChain {
    pub(in crate::gpu) fn exposure_flash(&self, lightning: f32) -> Flash {
        if self.settings.auto_exposure.is_none() {
            return Flash::default();
        }
        // A look multiplies the graded image, so it never enters the histogram.
        // Lightning is already in the scene. Ignore those samples until the strike fades.
        let brightness = match self.settings.colour_treatment > 0.0 && self.profile.is_some() {
            true => self.look.brightness.max(1.0),
            false => 1.0,
        };
        Flash { hold_meter: lightning > 0.0, stops: (brightness + lightning.clamp(0.0, 1.0)).log2() }
    }
}

/// The adapted exposure and its clock, handed from a pass to the one that replaces it when the chain is rebuilt
/// (any post-setting change), so a rebuild neither resets nor re-adapts the exposure.
pub(in crate::gpu) struct Carry {
    history: wgpu::Buffer,
    last: Option<Instant>,
}

pub(super) struct Exposure {
    meter: wgpu::ComputePipeline,
    history: wgpu::Buffer,
    params: wgpu::Buffer,
    binding: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    filter: Filter,
    tuning: AutoExposure,
    last: Option<Instant>,
}

impl Exposure {
    pub(super) fn new(
        device: &wgpu::Device,
        tuning: AutoExposure,
        cache: Option<&wgpu::PipelineCache>,
        carry: Option<Carry>,
    ) -> Self {
        let label = Some("auto-exposure");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label,
            source: wgpu::ShaderSource::Wgsl(include_str!("../../shaders/auto_exposure.wgsl").into()),
        });
        let meter = blackbox_gpu_passes::compile::compute(
            device,
            &wgpu::ComputePipelineDescriptor {
                label,
                layout: None,
                module: &module,
                entry_point: Some("meter"),
                compilation_options: Default::default(),
                cache,
            },
        );
        let buffer = |size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor { label, size, usage, mapped_at_creation: false })
        };
        let (history, last) = match carry {
            Some(carry) => (carry.history, carry.last),
            None => (buffer(4, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC), None),
        };
        let params = buffer(32, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let shader = filter_source(include_str!("../../shaders/exposure_apply.wgsl"));
        let filter = Filter::new(device, "auto-exposure", &shader).with_pipeline_cache(cache.cloned());
        Self { meter, history, params, binding: None, filter, tuning, last }
    }
    fn bind_scene(&mut self, ctx: &PassContext<'_>) -> wgpu::BindGroup {
        if let Some((view, group)) = &self.binding
            && view == &ctx.scene.color_view
        {
            return group.clone();
        }
        let group = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("exposure histogram"),
            layout: &self.meter.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&ctx.scene.color_view),
                },
                wgpu::BindGroupEntry { binding: 1, resource: self.history.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: self.params.as_entire_binding() },
            ],
        });
        self.binding = Some((ctx.scene.color_view.clone(), group.clone()));
        group
    }
    fn meter(&mut self, ctx: &PassContext<'_>, encoder: &mut wgpu::CommandEncoder) {
        let now = Instant::now();
        if ctx.flash.hold_meter {
            // Don't catch up by the duration of a flash, or consume a pending cut.
            self.last = self.last.map(|_| now);
            return;
        }
        let dt = self.last.replace(now).map_or(-1.0, |last| now.duration_since(last).as_secs_f32());
        let t = self.tuning;
        let params = Params {
            a: [t.neutral_log_luminance[0], t.neutral_log_luminance[1], t.min_ev, t.max_ev],
            b: [t.brighten_rate, t.darken_rate, t.compensation_ev, dt],
        };
        ctx.queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
        let group = self.bind_scene(ctx);
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("exposure histogram"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.meter);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
    }
}

impl PostPass for Exposure {
    fn name(&self) -> &'static str {
        "auto-exposure"
    }
    fn camera_cut(&mut self) {
        self.last = None;
    }
    fn take_exposure(&mut self) -> Option<Carry> {
        Some(Carry { history: self.history.clone(), last: self.last })
    }
    fn encode(&mut self, ctx: &PassContext<'_>, io: &PassIo<'_>, encoder: &mut wgpu::CommandEncoder) {
        self.meter(ctx, encoder);
        let params = Params { a: [0.0, ctx.flash.stops, 0.0, 0.0], ..Default::default() };
        self.filter.set_params(ctx.queue, &params);
        if self.last.is_some() {
            self.filter.copy_param_prefix(encoder, &self.history, 4);
        }
        self.filter.draw(
            ctx.device,
            encoder,
            &Draw {
                entry: "apply",
                src: io.input,
                src2: io.input,
                target: io.output,
                format: io.output_format,
                blend: Blend::Replace,
            },
        );
    }
}

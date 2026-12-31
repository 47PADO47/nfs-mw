//! The world effects on the renderer: `blackbox-gpu-passes` owns the buffers and pipelines, this wires
//! them to the device and exposes the layer on [`Renderer`].

use super::Renderer;
use super::timing::pair;
use crate::EffectLayer;

pub(super) use blackbox_gpu_passes::{Effects, ShadowReceiver, SoftDraw, SunShafts};

impl Renderer {
    /// Replace the world effects drawn in every following scene/capture, until replaced again.
    pub fn set_effects(&mut self, layer: &EffectLayer) {
        let distortion = layer.distortion.as_ref();
        let view = distortion.and_then(|d| self.texture_views.get(&d.texture.raw()));
        let regions = distortion.map_or(&[][..], |d| d.regions.as_slice());
        self.post.set_distortion(&self.device, view, regions);
        self.effects.upload(&self.device, &self.queue, layer);
        self.post.set_blur_emitters(&self.device, &self.queue, layer);
        let skipped = &self.light_runs.surface_only;
        let in_air = self.local_lights.iter().enumerate().filter(|(index, _)| !skipped.contains(index));
        let in_air: Vec<_> = in_air.map(|(_, light)| *light).collect();
        self.rain.upload(layer.rainfall.as_ref(), &in_air, &layer.fog_shelters);
        self.lamp_glare.sources.clone_from(&layer.flares);
        self.effects.upload_light_fog(
            layer.light_fog,
            &layer.fog_shelters,
            &in_air,
            self.experiments.local_light_fog_count as usize,
            self.experiments.local_light_fog_distance,
            self.experiments.local_light_fog_quality,
        );
    }

    /// Allocated capacities in vertices (surface, particle); counts may fall to zero while reused.
    pub fn effect_capacities(&self) -> [usize; 2] {
        [self.effects.surface_capacity(), self.effects.particle_capacity()]
    }

    /// Allocated additive-streak capacity in vertices; retained when the streak layer is cleared.
    pub fn streak_capacity(&self) -> usize {
        self.effects.streak_capacity()
    }
}

impl Renderer {
    /// Make the falling rain ready for a picture of `size` pixels in `format` with the scene of `targets` (default: the
    /// window's). Returns whether it rains.
    pub(super) fn prepare_rain(
        &mut self,
        targets: Option<&super::targets::SceneTargets>,
        frame: &crate::FrameParams,
        size: (u32, u32),
        format: wgpu::TextureFormat,
    ) -> bool {
        let blackbox_gfx::Projection::PerspectiveInfiniteReverse { fov_y, near, .. } = frame.projection else {
            return false;
        };
        let depth = targets.unwrap_or(&self.targets).depth_view();
        let view = blackbox_gpu_passes::RainView {
            view_proj: frame.view_proj(),
            camera: frame.camera_position,
            fov_y,
            near,
            size,
        };
        self.rain.prepare(&self.device, &self.queue, &view, depth, format)
    }

    pub(super) fn encode_soft_effects(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        frame: &crate::FrameParams,
        globals: &wgpu::BindGroup,
    ) {
        let soft = SoftDraw {
            target,
            depth,
            globals,
            inverse_view_proj: self.world_to_clip(frame).inverse(),
            camera_position: frame.camera_position,
            camera_cut: frame.camera_cut,
            local_fog_shadows: Some(blackbox_gpu_passes::LocalFogShadows {
                data: &self.shared.shadows.buffer,
                cloud: &self.shared.shadows.cloud,
                cascades: &self.shared.shadows.view,
                detail: &self.shared.shadows.detail,
                map: &self.shared.shadows.local,
                sampler: &self.shared.shadows.sampler,
            }),
        };
        self.effects.draw_light_haze(&self.device, &self.queue, encoder, &soft);
        self.effects.draw_marker_rings(&self.device, &self.queue, encoder, &soft);
        if let Some(view) = self.fog_view {
            self.effects.draw_light_fog(&self.device, &self.queue, encoder, &soft, view);
            let shafts = SunShafts {
                strength: match self.experiments.sun_shafts {
                    true => self.experiments.sun_shaft_strength,
                    false => 0.0,
                },
                clear: frame.surface_light.map_or(1.0, |light| light.reflective_specular_scale),
            };
            if let Some(timing) = &mut self.timing {
                timing.open(encoder, pair::SUN_SHAFTS);
            }
            self.effects.draw_sun_shafts(&self.device, &self.queue, encoder, &soft, shafts);
            if let Some(timing) = &mut self.timing {
                timing.close(encoder, pair::SUN_SHAFTS);
            }
        }
        self.effects.draw_soft(&self.device, &self.queue, encoder, &soft, |t| self.textures.get(t.raw()));
        self.effects.draw_flames(&self.device, &self.queue, encoder, &soft, |t| self.textures.get(t.raw()));
    }
}

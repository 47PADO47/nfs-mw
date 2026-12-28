//! Uniforms for main and reduced views share an explicit clipping contract.
use super::{
    Renderer,
    reflections::{CaptureKind, CaptureView},
    resources::Globals,
};
use crate::FrameParams;

impl Renderer {
    /// The texture LOD bias of a scene view's draws (`Globals::fog_range.z`).
    pub(super) fn scene_mip_bias(&self, reflection: bool, offscreen: bool) -> f32 {
        // A reflection, and a capture while a temporal upscaler is chosen, are drawn at their own size with no
        // upscale after, so the bias that matches texel density to the output would only sharpen them too much.
        match reflection || (offscreen && self.post.has_temporal()) {
            true => 0.0,
            false => self.upscale.texture_lod_bias,
        }
    }

    pub(super) fn scene_globals(
        &self,
        frame: &FrameParams,
        capture: Option<&CaptureView>,
        reduced: bool,
        offscreen: bool,
    ) -> Globals {
        let reflection = capture.is_some();
        let projected = capture.is_some_and(|v| v.kind == CaptureKind::Projected);
        let planar = capture.is_some_and(|v| v.kind == CaptureKind::Planar);
        let lit_cube = capture.is_some_and(|v| v.kind == CaptureKind::LitCube);
        let clip_plane = capture.map_or([0.0; 4], |v| v.clip_plane);
        let [r, g, b] = frame.clear_color;
        let [fog_start, fog_end] = frame.fog_range();
        let mip_bias = self.scene_mip_bias(reflection, offscreen);
        let (scatter_rayleigh, scatter_mie, to_sun) = match frame.scattering {
            Some(s) => (
                [s.rayleigh[0], s.rayleigh[1], s.rayleigh[2], 1.0 + s.fog.clamp(0.0, 1.0)],
                [s.mie[0], s.mie[1], s.mie[2], s.g],
                s.to_sun.normalize_or_zero().extend(s.distance_scale).to_array(),
            ),
            None => ([0.0; 4], [0.0; 4], [0.0; 4]),
        };
        let (surface_ambient, surface_diffuse) = match frame.surface_light {
            Some(l) => {
                ([l.ambient[0], l.ambient[1], l.ambient[2], 1.0], [l.diffuse[0], l.diffuse[1], l.diffuse[2], 0.0])
            }
            None => ([0.0; 4], [0.0; 4]),
        };
        Globals {
            view_proj: match reflection {
                true => frame.view_proj(),
                false => self.world_to_clip(frame),
            }
            .to_cols_array_2d(),
            // w asks for what is brighter than white (HDR output, or a look with a tone curve); reflection contracts stay SDR.
            camera_pos: frame
                .camera_position
                .extend(match !reflection && self.post.keeps_highlights() {
                    true => 2.0,
                    false => 1.0,
                })
                .to_array(),
            light_dir: frame
                .light_dir
                .normalize_or_zero()
                .extend(u8::from(self.experiments.original_world_materials || projected) as f32)
                .to_array(),
            fog_color: [r, g, b, frame.surface_light.map_or(1.0, |s| s.ambient_alpha)],
            fog_range: [
                fog_start,
                fog_end,
                mip_bias,
                match (projected, reflection || reduced) {
                    _ if planar => 4.0,
                    _ if lit_cube => 3.0,
                    (true, _) => 2.0,
                    (_, true) => 1.0,
                    _ => 0.0,
                },
            ],
            scatter_rayleigh,
            scatter_mie,
            to_sun,
            surface_ambient,
            surface_diffuse: [
                surface_diffuse[0],
                surface_diffuse[1],
                surface_diffuse[2],
                frame.scattering.map_or(1.0, |s| s.in_scatter_scale),
            ],
            camera_right: [
                frame.view.x_axis.x,
                frame.view.y_axis.x,
                frame.view.z_axis.x,
                match (self.experiments.enhanced_windows, self.glossy.is_some() && !reflection && !reduced) {
                    (false, _) => 0.0,
                    (true, false) => 1.0,
                    (true, true) => 2.0,
                },
            ],
            water: if self.experiments.enhanced_wet_surfaces {
                [
                    self.surface_water.car_wet,
                    self.surface_water.time,
                    self.surface_water.car_rain,
                    self.surface_water.car_flow,
                ]
            } else {
                [0.0; 4]
            },
            clip_plane,
            air: frame.scattering.map_or([0.0; 4], |s| [s.bank.base, s.bank.thinning, s.bank.sight, s.bank.glow]),
        }
    }
}

//! What `rain_film.wgsl` knows of the weather: the end of the shadow receiver's uniform.
use super::Renderer;
use blackbox_gfx::{FogShelter, FrameParams, Projection};
use bytemuck::Zeroable;

/// Roofs the scenery shaders test, nearest first.
const ROOFS: usize = 16;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Roof {
    bounds: [f32; 4],
    /// The ceiling (0: every height) and how many corners there are.
    info: [f32; 4],
    points: [[f32; 2]; 16],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(in crate::gpu) struct Params {
    wet: [f32; 4],
    air: [f32; 4],
    roofs: [Roof; ROOFS],
}

impl Renderer {
    /// Tell the scenery how wet it is. Dry weather and the original wet look write one zero row, and the shaders skip.
    pub(super) fn write_rain_film(&self, frame: &FrameParams, offset: u64) {
        let (water, options) = (self.surface_water, &self.experiments);
        let on = options.enhanced_wet_surfaces
            && options.original_world_materials
            && water.dampness > 0.0
            && matches!(frame.projection, Projection::PerspectiveInfiniteReverse { .. });
        if !on {
            self.queue.write_buffer(&self.shared.shadows.buffer, offset, bytemuck::bytes_of(&[0.0f32; 4]));
            return;
        }
        let mut params = Params::zeroed();
        let roofs = self.rain_roofs.iter().filter(|roof| (3..=16).contains(&roof.polygon.len())).take(ROOFS);
        for (out, roof) in params.roofs.iter_mut().zip(roofs) {
            out.bounds = roof.bounds;
            out.info = [roof.ceiling, roof.polygon.len() as f32, 0.0, 0.0];
            out.points[..roof.polygon.len()].copy_from_slice(&roof.polygon);
            params.wet[3] += 1.0;
        }
        params.wet[0] = water.dampness;
        params.wet[1] = water.puddle_threshold(options.puddle_coverage).unwrap_or(-1.0);
        params.wet[2] = options.puddle_scale;
        params.air = [water.pooling, water.drying, options.wet_light_strength, 0.0];
        self.queue.write_buffer(&self.shared.shadows.buffer, offset, bytemuck::bytes_of(&params));
    }

    /// The same roofs again keep the still picture of a menu.
    pub(super) fn take_rain_roofs(&mut self, roofs: Vec<FogShelter>) {
        if self.rain_roofs != roofs {
            self.touch_scene();
            self.rain_roofs = roofs;
        }
    }
}

#[cfg(test)]
#[path = "rain_film_tests.rs"]
mod tests;

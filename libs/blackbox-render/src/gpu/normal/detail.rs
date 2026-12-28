//! The road surface detail field (`RenderBackend::set_surface_detail`, `docs/specs/road-surface-detail.md`): the
//! slopes, roughness and height of a tiling, high-passed field in one mipmapped signed RGBA8 texture that
//! `road_surface.wgsl` reads at material binding 16. Zero is the mean, so a texture never written is a flat field.

use super::{Normal, Renderer, bindings::material_group};
use blackbox_gfx::SurfaceDetail;

/// Signed, so that zero (a new texture's content) is the mean.
pub(super) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Snorm;
/// Largest slope (rise over run) the texture stores; `road_surface.wgsl` decodes with the same range.
pub(super) const SLOPE_RANGE: f32 = 0.6;
/// Largest perceptual roughness offset the texture stores; `road_surface.wgsl` decodes with the same range.
pub(super) const ROUGHNESS_RANGE: f32 = 0.25;
/// The byte of [`SurfaceDetail`] data that stands for the mean.
const MEAN: u8 = 128;

/// The texture's levels, largest first, as `(side, rgba)` of signed bytes: R and G the slope along x and y (the
/// texture's u and v), B the roughness offset, A the height about its mean. Slopes are central differences across the
/// wrapping edges, so the field still tiles. `None` for a field that is not a square power of two or whose sizes disagree.
pub(super) fn levels(detail: &SurfaceDetail) -> Option<Vec<(u32, Vec<u8>)>> {
    let n = detail.size as usize;
    if n == 0 || !n.is_power_of_two() || detail.height.len() != n * n || detail.roughness.len() != n * n {
        return None;
    }
    if !detail.slope_per_step.is_finite() || !detail.roughness_per_step.is_finite() {
        return None;
    }
    let height = |x: usize, y: usize| f32::from(detail.height[(y % n) * n + x % n]) - f32::from(MEAN);
    let mut base = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let sx = 0.5 * (height(x + 1, y) - height(x + n - 1, y)) * detail.slope_per_step;
            let sy = 0.5 * (height(x, y + 1) - height(x, y + n - 1)) * detail.slope_per_step;
            let rough = (f32::from(detail.roughness[y * n + x]) - f32::from(MEAN)) * detail.roughness_per_step;
            base.extend([
                encode(sx, SLOPE_RANGE),
                encode(sy, SLOPE_RANGE),
                encode(rough, ROUGHNESS_RANGE),
                (i16::from(detail.height[y * n + x]) - i16::from(MEAN)) as i8 as u8,
            ]);
        }
    }
    Some(mips(n as u32, base))
}

fn mips(side: u32, base: Vec<u8>) -> Vec<(u32, Vec<u8>)> {
    let mut levels = vec![(side, base)];
    loop {
        let (side, last) = levels.last().expect("the base level");
        if *side <= 1 {
            break;
        }
        let next = (side / 2, halve(*side as usize, last));
        levels.push(next);
    }
    levels
}

fn encode(value: f32, range: f32) -> u8 {
    (value / range * 127.0).round().clamp(-127.0, 127.0) as i8 as u8
}

/// The 2x2 box average of a `side` x `side` signed RGBA8 level (slopes and offsets average linearly).
fn halve(side: usize, level: &[u8]) -> Vec<u8> {
    let half = side / 2;
    let mut out = Vec::with_capacity(half * half * 4);
    for y in 0..half {
        for x in 0..half {
            for c in 0..4 {
                let at = |dx: usize, dy: usize| i32::from(level[((2 * y + dy) * side + 2 * x + dx) * 4 + c] as i8);
                let sum = at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1);
                out.push((sum as f32 / 4.0).round() as i8 as u8);
            }
        }
    }
    out
}

/// A 1 x 1 field that was never written: flat.
pub(super) fn flat(device: &wgpu::Device) -> wgpu::TextureView {
    array_view(&create(device, 1, 1, 1))
}

fn array_view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

fn create(device: &wgpu::Device, side: u32, mips: u32, layers: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("road surface detail"),
        size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: layers },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// Premultiply colour before the box filter so transparent texels cannot darken a leaf's outline.
fn leaf_mips(side: u32, rgba: &[u8]) -> Option<Vec<(u32, Vec<u8>)>> {
    if rgba.len() != side as usize * side as usize * 4 {
        return None;
    }
    let mut base = Vec::with_capacity(rgba.len());
    for &[r, g, b, a] in rgba.as_chunks::<4>().0 {
        let scale = f32::from(a) * 127.0 / (255.0 * 255.0);
        base.extend([r, g, b, 255].map(|c| (f32::from(c) * scale).round() as u8));
    }
    Some(mips(side, base))
}

fn write_layer(queue: &wgpu::Queue, texture: &wgpu::Texture, layer: u32, levels: &[(u32, Vec<u8>)]) {
    for (level, (side, rgba)) in levels.iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d { x: 0, y: 0, z: layer },
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side * 4), rows_per_image: Some(*side) },
            wgpu::Extent3d { width: *side, height: *side, depth_or_array_layers: 1 },
        );
    }
}

impl Normal {
    /// Bind `view` as the detail field of every material.
    fn set_detail(&mut self, device: &wgpu::Device, view: wgpu::TextureView) {
        self.detail = view;
        for material in self.materials.iter_mut() {
            material.views[4] = self.detail.clone();
            material.bind_group = material_group(
                device,
                &self.material_layout,
                &self.sampler,
                &self.lighting,
                &material.views,
                &material.offset,
                &self.water,
                false,
            );
            material.water_group = None;
        }
    }
}

impl Renderer {
    /// Replace the road surface detail field. A field [`levels`] refuses leaves the current one.
    pub fn set_surface_detail(&mut self, detail: &SurfaceDetail) {
        self.set_surface_detail_with_leaves(detail, None);
    }

    /// The optional second array layer contains leaf artwork. Both layers share one sampler slot.
    pub fn set_surface_detail_with_leaves(&mut self, detail: &SurfaceDetail, atlas: Option<&[u8]>) {
        let Some(levels) = levels(detail) else {
            log::warn!("road surface detail: refused a {} texel field with mismatched data", detail.size);
            return;
        };
        let leaves = atlas.and_then(|rgba| leaf_mips(detail.size, rgba));
        let layers = 1 + u32::from(leaves.is_some());
        let texture = create(&self.device, detail.size, levels.len() as u32, layers);
        write_layer(&self.queue, &texture, 0, &levels);
        if let Some(leaves) = leaves {
            write_layer(&self.queue, &texture, 1, &leaves);
        }
        let view = array_view(&texture);
        let normal = self.normal.get_or_insert_with(|| {
            Normal::new(
                &self.device,
                &self.shared.bindings.globals_layout,
                &self.shared.glossy.material,
                &self.shared.bindings.sampler,
            )
        });
        normal.set_detail(&self.device, view);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(size: u32, height: impl Fn(usize, usize) -> u8) -> SurfaceDetail {
        let n = size as usize;
        SurfaceDetail {
            size,
            height: (0..n * n).map(|i| height(i % n, i / n)).collect(),
            roughness: vec![MEAN; n * n],
            slope_per_step: 0.01,
            roughness_per_step: 0.002,
        }
    }

    #[test]
    fn a_flat_field_stores_zero_slopes_at_every_level() {
        let levels = levels(&field(8, |_, _| MEAN)).expect("valid field");
        assert_eq!(levels.iter().map(|l| l.0).collect::<Vec<_>>(), [8, 4, 2, 1]);
        for (_, rgba) in &levels {
            assert!(rgba.iter().all(|&b| b == 0));
        }
    }

    #[test]
    fn slopes_follow_the_height_and_wrap_across_the_edges() {
        // A height rising by 2 steps per texel along x (wrapping from 7 back to 0).
        let levels = levels(&field(8, |x, _| MEAN + 2 * x as u8)).expect("valid field");
        let base = &levels[0].1;
        let texel = |x: usize, y: usize| &base[(y * 8 + x) * 4..(y * 8 + x) * 4 + 4];
        // Inside: slope = 2 steps * 0.01 = 0.02; stored 0.02 / 0.6 * 127 = 4.2.
        assert_eq!(texel(3, 5)[0] as i8, 4);
        assert_eq!(texel(3, 5)[1], 0, "no slope along y");
        // Across the wrapping edge the step is -14: the central difference sees it.
        assert!((texel(0, 0)[0] as i8) < 0 && (texel(7, 0)[0] as i8) < 0);
        assert_eq!(texel(3, 5)[3] as i8, 6, "alpha keeps the height about its mean");
        // A level below halves the field and keeps the average slope.
        assert_eq!(levels[1].1[(2 * 4 + 1) * 4] as i8, 4);
    }

    #[test]
    fn cutout_mips_keep_the_colour_of_covered_texels() {
        let rgba = [255, 0, 0, 255, 0, 255, 0, 0, 0, 0, 255, 0, 255, 255, 255, 0];
        let levels = leaf_mips(2, &rgba).expect("a 2 by 2 atlas");
        assert_eq!(levels[1].1, [32, 0, 0, 32]);
        assert!(leaf_mips(2, &rgba[..12]).is_none());
    }

    #[test]
    fn mismatched_fields_are_refused() {
        let mut detail = field(8, |_, _| MEAN);
        detail.roughness.pop();
        assert!(levels(&detail).is_none());
        assert!(levels(&field(6, |_, _| MEAN)).is_none(), "not a power of two");
        assert!(levels(&SurfaceDetail { slope_per_step: f32::NAN, ..field(8, |_, _| MEAN) }).is_none());
    }
}

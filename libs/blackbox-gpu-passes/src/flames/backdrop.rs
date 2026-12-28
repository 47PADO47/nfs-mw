//! Per-view colour behind the hot gas. Bound the copy to the projected proxy
//! boxes, and keep the allocation across frames, independently for each format.
use glam::{Mat4, Vec2, Vec3};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Backdrop {
    views: HashMap<wgpu::TextureFormat, wgpu::TextureView>,
    pub boxes: Vec<Mat4>,
}

fn region(boxes: &[Mat4], view_proj: Mat4, width: u32, height: u32) -> [u32; 4] {
    let size = Vec2::new(width as f32, height as f32);
    let mut lo = size;
    let mut hi = Vec2::ZERO;
    for model in boxes {
        let clip = view_proj * *model;
        let mut min = Vec2::splat(f32::INFINITY);
        let mut max = -min;
        let mut visible = 0;
        for i in 0..8 {
            let at = Vec3::new((i & 1) as f32, ((i >> 1) & 1) as f32, ((i >> 2) & 1) as f32);
            let point = clip * (at - Vec3::splat(0.5)).extend(1.0);
            if point.w <= 1e-5 {
                continue;
            }
            visible += 1;
            let xy = point.truncate().truncate() / point.w;
            let pixel = (xy * Vec2::new(0.5, -0.5) + Vec2::splat(0.5)) * size;
            min = min.min(pixel);
            max = max.max(pixel);
        }
        // An eye-plane crossing has unbounded projection. The effect can
        // still draw normally without reading scenery for that volume.
        if visible != 8 || max.min_element() < 0.0 || min.cmpge(size).any() {
            continue;
        }
        lo = lo.min(min);
        hi = hi.max(max);
    }
    if lo.cmpge(hi).any() {
        return [0; 4];
    }
    let start = (lo.floor() - 6.0).max(Vec2::ZERO);
    let extent = (hi.ceil() + 6.0).min(size) - start;
    [start.x as u32, start.y as u32, extent.x as u32, extent.y as u32]
}

/// The part of the view that `boxes` cover. A box that reaches behind the eye may cover all of it.
pub(super) fn cover(boxes: &[Mat4], view_proj: Mat4, width: u32, height: u32) -> Option<[u32; 4]> {
    let behind = |model: &Mat4| {
        let clip = view_proj * *model;
        let corners = (0..8).map(|i| Vec3::new((i & 1) as f32, ((i >> 1) & 1) as f32, ((i >> 2) & 1) as f32));
        corners.filter(|at| (clip * (*at - Vec3::splat(0.5)).extend(1.0)).w <= 1e-5).count()
    };
    if boxes.iter().any(|model| (1..8).contains(&behind(model))) {
        return Some([0, 0, width, height]);
    }
    let bounds = region(boxes, view_proj, width, height);
    (bounds[2] > 0 && bounds[3] > 0).then_some(bounds)
}

/// The size of a texture that holds `width` by `height` and what `old` held, with some room to grow.
pub(super) fn grown(device: &wgpu::Device, old: Option<wgpu::Extent3d>, width: u32, height: u32) -> wgpu::Extent3d {
    let grow = |n: u32| n.max(1).next_multiple_of(128).min(device.limits().max_texture_dimension_2d);
    wgpu::Extent3d {
        width: grow(width.max(old.map_or(0, |s| s.width))),
        height: grow(height.max(old.map_or(0, |s| s.height))),
        depth_or_array_layers: 1,
    }
}

impl Backdrop {
    pub fn capture(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Texture,
        view_proj: Mat4,
    ) -> (&wgpu::TextureView, [u32; 4]) {
        let format = target.format();
        let bounds = match target.usage().contains(wgpu::TextureUsages::COPY_SRC) && target.sample_count() == 1 {
            true => region(&self.boxes, view_proj, target.width(), target.height()),
            false => [0; 4],
        };
        let [x, y, width, height] = bounds;
        let old = self.views.get(&format).map(|view| view.texture().size());
        if old.is_none_or(|size| size.width < width || size.height < height) {
            let size = grown(device, old, width, height);
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("hot gas background"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            self.views.insert(format, texture.create_view(&Default::default()));
        }
        let view = &self.views[&format];
        if width != 0 && height != 0 {
            let mut source = target.as_image_copy();
            source.origin = wgpu::Origin3d { x, y, z: 0 };
            encoder.copy_texture_to_texture(
                source,
                view.texture().as_image_copy(),
                wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            );
        }
        (view, bounds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_copy_the_visible_jet_bounds_with_a_filter_margin() {
        let centred = Mat4::from_scale(Vec3::splat(0.25));
        let outside = Mat4::from_translation(Vec3::X * 3.0);
        assert_eq!(region(&[centred, outside], Mat4::IDENTITY, 1024, 512), [442, 218, 140, 76]);
        assert_eq!(region(&[outside], Mat4::IDENTITY, 1024, 512), [0; 4]);
        let edge = Mat4::from_translation(Vec3::Y) * centred;
        assert_eq!(region(&[edge], Mat4::IDENTITY, 1024, 512), [442, 0, 140, 38]);
        assert_eq!(cover(&[centred, outside], Mat4::IDENTITY, 1024, 512), Some([442, 218, 140, 76]));
        assert_eq!(cover(&[outside], Mat4::IDENTITY, 1024, 512), None);
        let eye = glam::camera::rh::proj::directx::perspective_infinite_reverse(1.0, 2.0, 0.1);
        assert_eq!(cover(&[Mat4::IDENTITY], eye, 1024, 512), Some([0, 0, 1024, 512]), "the eye is inside");
    }
}

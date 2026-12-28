//! The images between the stages of the blur, and the bind groups that hand them on.

use super::{FORMAT, STAGES};

/// A tile is 8 times 4 half-size pixels wide (`TILE` in the shader).
const STEPS: [u32; 2] = [8, 4];

/// What every bind group of the pass holds besides its images.
pub(super) struct Shared<'a> {
    pub layout: &'a wgpu::BindGroupLayout,
    pub sampler: &'a wgpu::Sampler,
    pub uniforms: &'a wgpu::Buffer,
}

pub(super) struct Images {
    full: (u32, u32),
    pub half: (u32, u32),
    /// What each stage writes: velocity, blocks of 8, tiles, neighbourhoods, light.
    views: [wgpu::TextureView; STAGES.len()],
    /// The groups, and the picture, vectors and depth they were made for.
    groups: Option<([wgpu::TextureView; 3], [wgpu::BindGroup; STAGES.len() + 1])>,
}

/// The sizes of the stages' images for a picture of `full` pixels.
fn sizes(full: (u32, u32)) -> [(u32, u32); STAGES.len()] {
    let part = |size: (u32, u32), by: u32| (size.0.div_ceil(by).max(1), size.1.div_ceil(by).max(1));
    let half = part(full, 2);
    let blocks = part(half, STEPS[0]);
    let tiles = part(blocks, STEPS[1]);
    [half, blocks, tiles, tiles, half]
}

impl Images {
    pub fn new(device: &wgpu::Device, full: (u32, u32)) -> Self {
        let sizes = sizes(full);
        let views = sizes.map(|(width, height)| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("motion blur stage"),
                    size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        });
        Self { full, half: sizes[0], views, groups: None }
    }

    pub fn fits(&self, full: (u32, u32)) -> bool {
        self.full == full
    }

    pub fn targets(&self) -> [&wgpu::TextureView; STAGES.len()] {
        self.views.each_ref()
    }

    /// The groups of the stages and of the composite, kept while the images they read stay the same.
    pub fn groups(
        &mut self,
        device: &wgpu::Device,
        shared: &Shared<'_>,
        given: [&wgpu::TextureView; 3],
    ) -> [wgpu::BindGroup; STAGES.len() + 1] {
        if let Some((_, groups)) = self.groups.as_ref().filter(|(made, _)| made.each_ref() == given) {
            return groups.clone();
        }
        let [picture, motion, depth] = given;
        let [velocity, blocks, tiles, around, light] = &self.views;
        // A stage never binds the image it writes; an input it does not read gets the picture.
        let reads = [
            [motion, picture, picture],
            [velocity, picture, picture],
            [blocks, picture, picture],
            [tiles, picture, picture],
            [picture, velocity, around],
            [picture, light, picture],
        ];
        let groups = reads.map(|[a, b, c]| {
            let image =
                |binding, view| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) };
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("motion blur stage"),
                layout: shared.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: shared.uniforms.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(shared.sampler) },
                    image(2, a),
                    image(3, b),
                    image(4, c),
                    image(5, depth),
                ],
            })
        });
        self.groups = Some((given.map(Clone::clone), groups.clone()));
        groups
    }
}

#[cfg(test)]
mod tests {
    use super::sizes;

    #[test]
    fn the_stages_cover_the_whole_picture_at_any_size() {
        assert_eq!(sizes((3840, 2160)), [(1920, 1080), (240, 135), (60, 34), (60, 34), (1920, 1080)]);
        assert_eq!(sizes((1, 1)), [(1, 1); 5]);
        let [half, blocks, tiles, ..] = sizes((1367, 771));
        assert_eq!(half, (684, 386));
        assert!(tiles.0 * 32 >= half.0 && tiles.1 * 32 >= half.1 && blocks.0 * 8 >= half.0);
    }
}

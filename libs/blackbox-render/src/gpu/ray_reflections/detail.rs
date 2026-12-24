//! The textures the rays read at full detail: the renderer's own, bound as an array, so a hit near the camera costs no
//! second copy of them. A texture without mip levels is the exception. Rays pick their level by distance, so it gets a
//! copy with levels.
use super::resample::Resampler;
use std::collections::{HashMap, HashSet};

/// The slots of the array, which is the most textures of any quality (`cache::budget`).
pub(in crate::gpu) const SLOTS: u32 = 384;
/// Textures this small gain nothing over the fallback layers (`atlas.rs`), nor from levels of their own.
const SMALL: u32 = 128;

pub(super) struct Detail {
    layout: wgpu::BindGroupLayout,
    resampler: Resampler,
    white: wgpu::TextureView,
    slots: HashMap<usize, u32>,
    free: Vec<u32>,
    views: Vec<wgpu::TextureView>,
    /// The slots that show a copy.
    copies: HashMap<usize, wgpu::Texture>,
    /// Textures that changed since their slot was filled (`refresh`).
    outdated: HashSet<usize>,
    /// The finest side the rays read, in pixels.
    size: u32,
    /// `views` changed since the last [`Detail::group`].
    changed: bool,
}

impl Detail {
    pub fn new(device: &wgpu::Device, resampler: Resampler, quality: u32) -> Self {
        let (size, capacity) = super::cache::budget(quality);
        let white = copy(device, 1).create_view(&Default::default());
        Self {
            layout: layout(device),
            resampler,
            views: vec![white.clone(); SLOTS as usize],
            white,
            slots: HashMap::new(),
            free: (0..capacity.min(SLOTS)).rev().collect(),
            copies: HashMap::new(),
            outdated: HashSet::new(),
            size,
            changed: true,
        }
    }
    pub fn size(&self) -> u32 {
        self.size
    }
    pub fn capacity(&self) -> usize {
        self.slots.len() + self.free.len()
    }
    pub fn len(&self) -> usize {
        self.slots.len()
    }
    /// The memory of the copies; the other slots show textures that are there anyway.
    pub fn bytes(&self) -> u64 {
        self.copies.values().map(super::resample::bytes).sum()
    }
    pub fn retain(&mut self, handles: &HashSet<usize>) {
        let removed: Vec<_> = self.slots.keys().copied().filter(|h| !handles.contains(h)).collect();
        for handle in removed {
            self.forget(handle);
        }
    }
    pub fn can_fit(&self, handle: usize) -> bool {
        self.slots.contains_key(&handle) || !self.free.is_empty()
    }
    /// The slot showing `handle`'s texture, filling a free one on first use.
    pub fn slot(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        handle: usize,
        view: &wgpu::TextureView,
    ) -> Option<u32> {
        if let Some(slot) = self.slots.get(&handle) {
            return Some(*slot);
        }
        let slot = self.free.pop()?;
        self.slots.insert(handle, slot);
        self.fill(device, encoder, handle, view);
        Some(slot)
    }
    fn fill(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        handle: usize,
        view: &wgpu::TextureView,
    ) {
        let Some(&slot) = self.slots.get(&handle) else { return };
        let source = view.texture();
        let side = source.width().max(source.height());
        if source.mip_level_count() > 1 || side <= SMALL {
            self.copies.remove(&handle);
            self.show(slot, view.clone());
            return;
        }
        let side = side.next_power_of_two().min(self.size);
        let kept = self.copies.get(&handle).filter(|copy| copy.width() == side).cloned();
        let target = kept.unwrap_or_else(|| copy(device, side));
        self.resampler.draw(device, encoder, view, &target, 0);
        self.show(slot, target.create_view(&Default::default()));
        self.copies.insert(handle, target);
    }
    fn show(&mut self, slot: u32, view: wgpu::TextureView) {
        let shown = &mut self.views[slot as usize];
        self.changed |= *shown != view;
        *shown = view;
    }
    /// `handle` shows another picture, or keeps it in another texture; its slot, if it has one, is filled again by the
    /// next [`refresh`](Self::refresh).
    pub fn outdate(&mut self, handle: usize) {
        if self.slots.contains_key(&handle) {
            self.outdated.insert(handle);
        }
    }
    /// Fill the outdated slots again, each in its place (recorded into `encoder`).
    pub fn refresh(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        views: &HashMap<usize, wgpu::TextureView>,
    ) {
        for handle in std::mem::take(&mut self.outdated) {
            if let Some(view) = views.get(&handle) {
                self.fill(device, encoder, handle, view);
            }
        }
    }
    pub fn forget(&mut self, handle: usize) {
        self.outdated.remove(&handle);
        self.copies.remove(&handle);
        if let Some(slot) = self.slots.remove(&handle) {
            self.show(slot, self.white.clone());
            self.free.push(slot);
        }
    }
    /// The array for the shaders, when it differs from the last one given.
    pub fn group(&mut self, device: &wgpu::Device) -> Option<wgpu::BindGroup> {
        std::mem::take(&mut self.changed).then(|| {
            let views: Vec<_> = self.views.iter().collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("RT detail textures"),
                layout: &self.layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureViewArray(&views),
                }],
            })
        })
    }
}

/// A square texture of `side` pixels with all its levels.
fn copy(device: &wgpu::Device, side: u32) -> wgpu::Texture {
    super::resample::target(device, "RT detail texture copy", side, 1)
}

/// The group of the array in a pass that draws the scene with rays. When a draw changes a group, wgpu binds every later
/// one again and looks at each texture in it, so the array goes first and the small ray scene takes the last place.
pub(in crate::gpu) const GROUP: u32 = 0;
/// The group of the ray scene and the view's globals in such a pass.
pub(in crate::gpu) const SCENE_GROUP: u32 = 4;

/// `source`, a shader that keeps the view's globals in group 0, with them in [`SCENE_GROUP`].
pub(in crate::gpu) fn with_scene_group(source: &str) -> String {
    source.replace("@group(0)", &format!("@group({SCENE_GROUP})"))
}

/// The layout of the array. It has a group of its own: a group with an array may hold no uniform buffer.
pub(in crate::gpu) fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("RT detail textures"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: std::num::NonZeroU32::new(SLOTS),
        }],
    })
}

#[cfg(test)]
#[path = "detail_tests.rs"]
mod tests;

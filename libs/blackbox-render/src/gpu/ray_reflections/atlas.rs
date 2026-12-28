//! Bounded reflection-only texture array: a small copy of every texture a ray can hit. The textures near the camera are
//! read at full detail instead (`detail.rs`).
use super::resample::{self, Resampler};
use std::collections::{HashMap, HashSet};

pub(super) struct Atlas {
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub resampler: Resampler,
    layers: HashMap<usize, u32>,
    free: Vec<u32>,
    /// Textures whose picture changed since their layer was made (`repaint`).
    outdated: HashSet<usize>,
}
impl Atlas {
    pub fn new(device: &wgpu::Device) -> Self {
        Self::sized(device, 128, 2048)
    }
    pub fn bytes(&self) -> u64 {
        resample::bytes(&self.texture)
    }
    pub fn retain(&mut self, handles: &std::collections::HashSet<usize>) {
        let removed: Vec<_> = self.layers.keys().copied().filter(|h| !handles.contains(h)).collect();
        for handle in removed {
            self.forget(handle);
        }
    }
    pub fn len(&self) -> usize {
        self.layers.len()
    }
    fn sized(device: &wgpu::Device, size: u32, capacity: u32) -> Self {
        let count = device.limits().max_texture_array_layers.min(capacity);
        let texture = resample::target(device, "RT reflection texture atlas", size, count);
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        Self {
            texture,
            view,
            resampler: Resampler::new(device),
            layers: HashMap::new(),
            free: (0..count).rev().collect(),
            outdated: HashSet::new(),
        }
    }
    /// The layer holding `handle`'s texture, resampling it into a free layer (recorded into `encoder`) on first use.
    pub fn layer(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        handle: usize,
        view: &wgpu::TextureView,
    ) -> Option<u32> {
        if let Some(layer) = self.layers.get(&handle) {
            return Some(*layer);
        }
        let Some(layer) = self.free.pop() else {
            log::warn!("RT reflection texture atlas is full");
            return None;
        };
        self.resampler.draw(device, encoder, view, &self.texture, layer);
        self.layers.insert(handle, layer);
        Some(layer)
    }
    /// The picture of `handle` changed; its layer, if it has one, is made again by the next [`repaint`](Self::repaint).
    pub fn outdate(&mut self, handle: usize) {
        if self.layers.contains_key(&handle) {
            self.outdated.insert(handle);
        }
    }
    /// Make the outdated layers again, each in its place (recorded into `encoder`).
    pub fn repaint(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        views: &HashMap<usize, wgpu::TextureView>,
    ) {
        for handle in std::mem::take(&mut self.outdated) {
            if let Some((layer, view)) = self.layers.get(&handle).zip(views.get(&handle)) {
                self.resampler.draw(device, encoder, view, &self.texture, *layer);
            }
        }
    }
    pub fn forget(&mut self, handle: usize) {
        self.outdated.remove(&handle);
        if let Some(layer) = self.layers.remove(&handle) {
            self.free.push(layer);
        }
    }
}

#[cfg(test)]
#[path = "atlas_tests.rs"]
mod tests;

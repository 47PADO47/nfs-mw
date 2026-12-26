//! The big shared textures follow the camera (`texture_stream.rs`).

use super::*;

impl Residency {
    /// The height of the picture in pixels and the tangent of half its field of view, which say from how far a texel can be seen.
    pub fn set_view(&mut self, height: u32, half_tangent: f32) {
        self.shared.stream.set_view(height, half_tangent);
    }

    pub(super) fn stream_textures(&mut self, renderer: &mut dyn RenderBackend, centres: &[[f32; 2]]) {
        let SectionResources { stream, texture_uses, .. } = &mut self.shared;
        let tiles = self.tiles.values().filter_map(|state| match state {
            TileState::Resident { resources, .. } => Some(&resources.texture_uses),
            TileState::Requested => None,
        });
        stream.follow_route(self.ahead.route.iter().map(|place| (place.at.to_array(), place.half_tangent)));
        let uses = std::iter::once(&*texture_uses).chain(tiles).flatten();
        stream.advance(renderer, centres, self.visual_revision, self.settled, uses);
    }
}

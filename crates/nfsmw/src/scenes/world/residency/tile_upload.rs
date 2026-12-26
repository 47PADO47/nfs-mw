//! A tile part way to the GPU. The largest hold the work of several frames, and the loading screen over a concealed world
//! has to keep moving.

use std::ops::Range;
use std::time::Instant;

use nfsmw_data::world::{solid_upload_bytes, texture_upload_bytes};

use super::shared_upload::part_of;
use super::*;

/// What a frame has left to upload.
pub(super) struct Allowance {
    pub budget: usize,
    pub until: Instant,
    pub spent: usize,
}

impl Allowance {
    /// Whether `bytes` more fit. The first upload of a frame always does, so one bigger than the budget still gets through.
    pub fn allows(&self, bytes: usize) -> bool {
        self.spent == 0 || self.spent + bytes <= self.budget && Instant::now() < self.until
    }
}

/// A section whose first textures, and after all of those its first models, are up.
pub(super) struct TileUpload {
    pub data: SectionData,
    pub resources: SectionResources,
    textures: usize,
    solids: usize,
}

impl TileUpload {
    pub fn new(data: SectionData, texture_discard: u32) -> Self {
        let resources = SectionResources::with_texture_detail(texture_discard);
        Self { data, resources, textures: 0, solids: 0 }
    }

    /// Uploads parts for as long as `allowance` has room; true once all of them are up.
    pub fn advance(
        &mut self,
        renderer: &mut dyn RenderBackend,
        shared: &SectionResources,
        allowance: &mut Allowance,
    ) -> bool {
        let _trace = blackbox_trace::scope("World: upload tile parts");
        while self.textures < self.data.textures.len() {
            let part = self.texture_part();
            let decoded = self.data.decoded.get(part.clone()).unwrap_or_default();
            let textures = &self.data.textures[part.clone()];
            let bytes = texture_upload_bytes(textures, decoded);
            if !allowance.allows(bytes) {
                return false;
            }
            allowance.spent += bytes.max(1);
            self.resources.upload_streamed(renderer, textures, decoded, &self.data.finer);
            self.textures = part.end;
        }
        while self.solids < self.data.solids.len() {
            let solids = &self.data.solids;
            let part = part_of(self.solids, solids.len(), |i| solid_upload_bytes(&solids[i..=i]));
            let bytes = solid_upload_bytes(&solids[part.clone()]);
            if !allowance.allows(bytes) {
                return false;
            }
            allowance.spent += bytes.max(1);
            self.resources.upload_solid_list(renderer, &solids[part.clone()], shared, false);
            self.solids = part.end;
        }
        true
    }

    fn texture_part(&self) -> Range<usize> {
        let decoded = |i: usize| self.data.decoded.get(i).and_then(Option::as_ref).map(Vec::len);
        let bytes = |i: usize| decoded(i).unwrap_or(self.data.textures[i].data.len());
        part_of(self.textures, self.data.textures.len(), bytes)
    }
}

impl Residency {
    /// Goes on with the tile the last frame left part way; false when it takes this frame's allowance too.
    pub(super) fn finish_begun(&mut self, renderer: &mut dyn RenderBackend, allowance: &mut Allowance) -> bool {
        let Some(mut tile) = self.begun.take() else { return true };
        if !matches!(self.tiles.get(&tile.data.index), Some(TileState::Requested)) {
            tile.resources.release(renderer); // no longer wanted
            return true;
        }
        self.note_progress();
        // Its last part and making it a tile are both work: a frame whose time is up leaves the second to the next.
        if !tile.advance(renderer, &self.shared, allowance) || !allowance.allows(0) {
            self.begun = Some(tile);
            return false;
        }
        self.place_tile(renderer, tile.data, tile.resources, false);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::shadow_tests::fixture;
    use super::super::upload::tests::{arrived_tile, big_solid};
    use super::*;

    #[test]
    fn a_large_tile_of_a_concealed_world_goes_up_over_several_frames() {
        let (mut residency, mut renderer) = fixture();
        residency.shared_ready = true;
        residency.tiles.insert(99, TileState::Requested);
        let mut tile = arrived_tile(99);
        let each = CONCEALED_UPLOAD_BYTES_PER_FRAME / 2 + 1;
        tile.solids = (0..3).map(|hash| big_solid(hash, each)).collect();
        residency.arrived.push_back(tile);
        residency.upload_arrived(&mut renderer);
        assert!(residency.begun.is_some() && matches!(residency.tiles.get(&99), Some(TileState::Requested)));
        for _ in 0..3 {
            residency.upload_arrived(&mut renderer);
        }
        let Some(TileState::Resident { resources, .. }) = residency.tiles.get(&99) else { panic!("it is up") };
        assert_eq!(resources.meshes.len(), 3);
        assert!(residency.begun.is_none());
    }

    #[test]
    fn a_tile_that_is_dropped_part_way_is_let_go() {
        let (mut residency, mut renderer) = fixture();
        residency.begun = Some(TileUpload::new(arrived_tile(99), 0));
        residency.upload_arrived(&mut renderer);
        assert!(residency.begun.is_none() && !residency.tiles.contains_key(&99));
    }
}

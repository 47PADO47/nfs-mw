//! Taking arrived tiles to the GPU, within a per-frame byte budget.

use std::time::{Duration, Instant};

use super::tile_upload::{Allowance, TileUpload};
use super::*;

/// How long a frame uploads while the world is concealed. What it uploads costs the frame's drawing some more.
const CONCEALED_UPLOAD_TIME: Duration = Duration::from_millis(10);

/// Check between tiles so textures, meshes, props and collision still become resident together.
const PREFETCH_TIME: Duration = Duration::from_millis(1);

impl Residency {
    /// The bytes of section data to upload this frame. The world is concealed until it has been ready once, so it can
    /// take a bigger share of the frame then than it can while it is shown.
    pub(super) fn upload_budget(&self) -> usize {
        match self.settled {
            true => UPLOAD_BYTES_PER_FRAME,
            false => CONCEALED_UPLOAD_BYTES_PER_FRAME,
        }
    }

    /// When this frame stops uploading. The loading screen over a concealed world keeps moving; a world that is shown has a
    /// budget small enough without.
    pub(super) fn upload_until(&self) -> Instant {
        let time = match self.settled {
            true => Duration::from_secs(1),
            false => CONCEALED_UPLOAD_TIME,
        };
        Instant::now() + time
    }

    /// Upload arrived sections, the wanted ones first and the oldest first among them, until the frame's byte budget
    /// is spent. In lockstep, all of them in tile order once every request has arrived (`residency/lockstep.rs`).
    pub(super) fn upload_arrived(&mut self, renderer: &mut dyn RenderBackend) {
        self.upload_until_deadline(renderer, Instant::now() + PREFETCH_TIME);
    }

    fn upload_until_deadline(&mut self, renderer: &mut dyn RenderBackend, deadline: Instant) {
        if self.arrived.is_empty() && self.begun.is_none() || self.holds_uploads() {
            return;
        }
        let lockstep = self.lockstep_order();
        // A scripted route has its own lookahead. Preserve the order and timing of those uploads.
        let timed = self.settled && !lockstep && self.ahead.route.is_empty();
        let priority = |data: &SectionData| {
            self.wanted_set.contains(&data.index)
                || timed && (self.mod_wanted.binary_search(&data.index).is_ok() || !data.collision.is_empty())
        };
        let mut urgent = 0;
        if !lockstep {
            let arrivals = self.arrived.make_contiguous();
            arrivals.sort_by_key(|data| !priority(data));
            urgent = arrivals.partition_point(priority);
        }
        let mut allowance = Allowance { budget: self.upload_budget(), until: self.upload_until(), spent: 0 };
        if !self.finish_begun(renderer, &mut allowance) {
            return;
        }
        let mut uploaded = false;
        while !self.arrived.is_empty() {
            // Admit one whole tile even after a slow frame to keep the stream moving.
            if timed && uploaded && urgent == 0 && Instant::now() >= deadline {
                break;
            }
            urgent = urgent.saturating_sub(1);
            let mut data = self.arrived.pop_front().unwrap();
            // A tile streamed again because the trees variant changed replaces the resident one (`trees.rs`).
            let refreshing = self.take_refresh(data.index);
            if !refreshing && !matches!(self.tiles.get(&data.index), Some(TileState::Requested)) {
                continue; // no longer wanted
            }
            if !self.settled && !lockstep && !refreshing {
                keep_prepared(&mut data, &self.catalog, &self.override_groups);
                self.begun = Some(TileUpload::new(data, self.texture_discard.unwrap_or(0)));
                match self.finish_begun(renderer, &mut allowance) {
                    true => continue,
                    false => break,
                }
            }
            let bytes = data.upload_bytes();
            if !lockstep && !allowance.allows(bytes) {
                if refreshing {
                    self.refresh.insert(data.index); // it still replaces the tile, in a later frame
                }
                self.arrived.push_front(data);
                break;
            }
            allowance.spent += bytes;
            self.note_progress();
            self.upload_tile(renderer, data, refreshing);
            uploaded = true;
        }
    }

    /// Put a section on the GPU as a tile. A `refreshing` section replaces the tile that is resident under its index: the same
    /// map tile with other models, so its collision stays as it is and the old resources are released.
    fn upload_tile(&mut self, renderer: &mut dyn RenderBackend, mut data: SectionData, refreshing: bool) {
        keep_prepared(&mut data, &self.catalog, &self.override_groups);
        let mut resources = SectionResources::with_texture_detail(self.texture_discard.unwrap_or(0));
        resources.upload_textures(renderer, &data);
        resources.upload_meshes(renderer, &data, &self.shared);
        self.place_tile(renderer, data, resources, refreshing);
    }

    /// Makes a section whose textures and models are up a tile.
    pub(super) fn place_tile(
        &mut self,
        renderer: &mut dyn RenderBackend,
        mut data: SectionData,
        mut resources: SectionResources,
        refreshing: bool,
    ) {
        let _trace = blackbox_trace::scope("World: place tile");
        resources.emitters = std::mem::take(&mut data.emitters);
        resources.anims = std::mem::take(&mut data.anims);
        resources.scrolls = std::mem::take(&mut data.scrolls);
        let spans = take_spans(&mut data);
        let prepared = take_prepared(&mut data, &self.catalog, &self.override_groups);
        let (mut placed, unresolved) = resolve_placed(&prepared.placed, &resources, &self.shared);
        for (index, object) in placed.iter_mut().enumerate() {
            object.key = keys::tile(data.index, index);
        }
        let packs = data.collision.iter().map(|p| p.section).collect();
        if !refreshing {
            self.unresolved += unresolved;
            for pack in data.collision {
                self.insert_collision(pack, data.index);
            }
        }
        resources.texture_uses = self.shared.uses_of(&prepared.placed, spans);
        for frame in resources.anims.iter().flat_map(|anim| &anim.frames) {
            self.shared.stream.pin(*frame);
        }
        resources.reflection_placed = resolve_reflections(&prepared.reflections, &resources, &self.shared);
        if let Some(parking) = prepared.parking {
            parking.seat(&mut placed, &mut resources, &self.shared, &self.collision);
        }
        self.props.add_tile(data.index, &mut placed);
        for (index, reflected) in resources.reflection_placed.iter_mut().enumerate() {
            reflected.bind_player(&placed, keys::tile(data.index, index | (1 << 31)));
        }
        let resident = TileState::Resident { resources: Box::new(resources), placed, packs };
        if let Some(TileState::Resident { resources: old, .. }) = self.tiles.insert(data.index, resident) {
            old.release(renderer);
        }
        self.visual_revision = self.visual_revision.wrapping_add(1);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::shadow_tests::fixture;
    use super::*;
    use crate::modding::content::replace::TEST_LOCK;

    pub fn arrived_tile(index: usize) -> SectionData {
        SectionData {
            index,
            shared: false,
            solids: Vec::new(),
            textures: Vec::new(),
            decoded: Vec::new(),
            finer: Vec::new(),
            anims: Vec::new(),
            scrolls: Vec::new(),
            scenery: Vec::new(),
            spawners: Vec::new(),
            emitters: Vec::new(),
            collision: Vec::new(),
            prepared: None,
        }
    }

    /// A model of about `bytes` of vertices.
    pub fn big_solid(hash: u32, bytes: usize) -> blackbox_solid::Solid {
        let vertex = blackbox_solid::Vertex { position: [0.0; 3], normal: [0.0; 3], color_bgra: [0; 4], uv: [0.0; 2] };
        let mut big = crate::scenes::world::resident::mesh_lifetime_tests::solid("big", hash);
        big.vertices = vec![vertex; bytes / 32];
        big
    }

    #[test]
    fn a_late_prefetch_waits_behind_visible_tiles_and_progresses_next_frame() {
        let (mut residency, mut renderer) = fixture();
        residency.settled = true;
        residency.wanted_set.extend([98, 99]);
        for index in [97, 98, 99] {
            residency.tiles.insert(index, TileState::Requested);
            residency.arrived.push_back(arrived_tile(index));
        }
        residency.upload_until_deadline(&mut renderer, Instant::now());
        assert!(residency.pack_resident(98) && residency.pack_resident(99));
        assert!(!residency.pack_resident(97));
        assert_eq!(residency.arrived.front().unwrap().index, 97);
        residency.upload_until_deadline(&mut renderer, Instant::now());
        assert!(residency.pack_resident(97));
    }

    #[test]
    fn a_late_frame_still_installs_every_lockstep_arrival() {
        let (mut residency, mut renderer) = fixture();
        residency.settled = true;
        residency.set_lockstep(true);
        for index in [99, 98] {
            residency.tiles.insert(index, TileState::Requested);
            residency.arrived.push_back(arrived_tile(index));
        }
        residency.upload_until_deadline(&mut renderer, Instant::now());
        assert!(residency.pack_resident(98) && residency.pack_resident(99));
    }

    #[test]
    fn an_expired_deadline_keeps_collision_and_map_packs_ahead_of_prefetch() {
        let (mut residency, mut renderer) = fixture();
        residency.settled = true;
        residency.mod_wanted.push(98);
        for index in [97, 98, 99] {
            residency.tiles.insert(index, TileState::Requested);
            let mut tile = arrived_tile(index);
            if index == 99 {
                tile.collision.push(blackbox_collision::CollisionPack {
                    section: 99,
                    instances: vec![],
                    articles: vec![],
                    objects: vec![],
                });
            }
            residency.arrived.push_back(tile);
        }
        residency.upload_until_deadline(&mut renderer, Instant::now());
        assert!(residency.pack_resident(98) && residency.pack_resident(99));
        assert_eq!(residency.arrived.front().unwrap().index, 97);
    }

    #[test]
    fn scripted_lookahead_keeps_the_byte_only_budget() {
        let (mut residency, mut renderer) = fixture();
        residency.settled = true;
        residency.ahead.route.push(super::super::ahead::RoutePlace { at: glam::Vec2::ZERO, half_tangent: None });
        for index in [97, 98] {
            residency.tiles.insert(index, TileState::Requested);
            residency.arrived.push_back(arrived_tile(index));
        }
        residency.upload_until_deadline(&mut renderer, Instant::now());
        assert!(residency.pack_resident(97) && residency.pack_resident(98));
    }

    #[test]
    fn the_world_uploads_more_per_frame_while_it_is_concealed() {
        let (mut residency, _) = fixture();
        assert!(!residency.settled);
        assert_eq!(residency.upload_budget(), CONCEALED_UPLOAD_BYTES_PER_FRAME);
        residency.settled = true;
        assert_eq!(residency.upload_budget(), UPLOAD_BYTES_PER_FRAME);
        const { assert!(CONCEALED_UPLOAD_BYTES_PER_FRAME > UPLOAD_BYTES_PER_FRAME) };
    }

    #[test]
    fn residency_settles_once_complete() {
        let (mut residency, mut renderer) = fixture();
        assert!(!residency.settled);
        residency.update(&mut renderer, -1.0, 0.0);
        assert!(residency.complete());
        assert!(residency.settled, "the first complete frame latches the shown-world budget");
    }

    #[test]
    fn an_arrival_nobody_requested_is_dropped_without_a_tile() {
        let (mut residency, mut renderer) = fixture();
        residency.update(&mut renderer, -1.0, 0.0);
        // A request the zone dropped: its section arrives late, and no tile waits for it.
        residency.arrived.push_back(arrived_tile(99));
        residency.upload_arrived(&mut renderer);
        assert!(residency.arrived.is_empty());
        assert!(!residency.tiles.contains_key(&99));
    }

    #[test]
    fn a_tile_streamed_again_replaces_the_resident_one_and_a_stray_arrival_does_not() {
        // Replacements that change meanwhile would stream the tile again.
        let _lock = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let (mut residency, mut renderer) = fixture();
        residency.update(&mut renderer, -1.0, 0.0);
        residency.tiles.insert(99, TileState::Requested);
        residency.arrived.push_back(arrived_tile(99));
        residency.upload_arrived(&mut renderer);
        let first = residency.visual_revision;
        residency.arrived.push_back(arrived_tile(99));
        residency.upload_arrived(&mut renderer);
        assert_eq!(residency.visual_revision, first, "nobody asked for it again: dropped");
        residency.refresh.insert(99);
        residency.arrived.push_back(arrived_tile(99));
        residency.upload_arrived(&mut renderer);
        assert!(residency.refresh.is_empty(), "the refresh was taken");
        assert_ne!(residency.visual_revision, first, "the tile was uploaded again");
        assert!(matches!(residency.tiles.get(&99), Some(TileState::Resident { .. })));
    }

    #[test]
    fn a_tile_streamed_again_that_waits_for_the_next_frames_budget_still_replaces_the_resident_one() {
        let (mut residency, mut renderer) = fixture();
        residency.update(&mut renderer, -1.0, 0.0);
        residency.settled = true;
        for index in [98, 99] {
            let resident = TileState::Resident { resources: Default::default(), placed: vec![], packs: vec![] };
            residency.tiles.insert(index, resident);
            residency.refresh.insert(index);
            let mut tile = arrived_tile(index);
            tile.solids.push(big_solid(index as u32, UPLOAD_BYTES_PER_FRAME));
            residency.arrived.push_back(tile);
        }
        residency.upload_arrived(&mut renderer);
        assert_eq!(residency.arrived.len(), 1, "the second one is over the budget");
        assert_eq!(residency.refresh.len(), 1, "and is still waited for");
        residency.upload_arrived(&mut renderer);
        assert!(residency.refresh.is_empty());
        for index in [98, 99] {
            let Some(TileState::Resident { resources, .. }) = residency.tiles.get(&index) else { panic!() };
            assert!(resources.meshes.contains_key(&(index as u32)), "tile {index} has its new model");
        }
    }

    #[test]
    fn a_requested_arrival_becomes_resident() {
        let (mut residency, mut renderer) = fixture();
        residency.update(&mut renderer, -1.0, 0.0);
        residency.tiles.insert(99, TileState::Requested);
        residency.arrived.push_back(arrived_tile(99));
        residency.upload_arrived(&mut renderer);
        assert!(matches!(residency.tiles.get(&99), Some(TileState::Resident { .. })));
    }
}

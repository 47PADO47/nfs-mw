//! Putting the shared sets (V/X/Y/Z: 2,734 models, 2,111 textures) on the GPU over several frames instead of in one.
//! The world is concealed until it is ready, so the load can take as many frames as its byte budget needs, and the
//! frontend's loading screen keeps moving meanwhile.
//!
//! The steps run in the order the one-frame version ran them, because the models of one set refer to the textures of
//! another: every set's textures, the global textures, every set's models, the global models and the sky, then the
//! placements.

use std::ops::Range;
use std::time::Instant;

use nfsmw_data::world::{solid_upload_bytes, texture_upload_bytes};

use super::*;

/// What a placement step is charged against the budget: it uploads nothing, but it is work for the frame thread.
const PLACE_COST: usize = 1 << 20;
/// A set goes up in parts of about this many bytes, so that a frame can stop inside one.
const PART_BYTES: usize = 2 << 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    /// The textures of `pending[next]`, from `part` on.
    Textures,
    /// The global textures, from `part` on.
    Globals,
    /// The surface layers, and the animations of the global packs and of the sets.
    Layers,
    /// The models of `pending[next]`, from `part` on.
    Meshes,
    /// The global models, and the sky.
    GlobalSolids,
    /// The placements of `pending[next]`.
    Place,
    Done,
}

/// The shared sets part way to the GPU.
pub(super) struct SharedUpload {
    shared: SectionResources,
    pending: Vec<SectionData>,
    globals: GlobalTextures,
    stage: Stage,
    /// The set the current stage works on, for the stages that go set by set.
    next: usize,
    /// The first texture or model of that set that is not up yet.
    part: usize,
    sky: Option<super::super::sky::Sky>,
    placed: Vec<Placed>,
    unresolved: usize,
    /// The mods' variation maps and decals, being read.
    layers: Option<crate::modding::content::surfaces::Loading>,
}

/// A finished shared upload.
pub(super) struct SharedUploaded {
    pub shared: SectionResources,
    pub sky: super::super::sky::Sky,
    pub placed: Vec<Placed>,
    pub unresolved: usize,
}

impl SharedUpload {
    pub fn new(pending: Vec<SectionData>, globals: GlobalTextures, texture_discard: u32) -> Self {
        Self {
            shared: SectionResources::with_texture_detail(texture_discard),
            pending,
            globals,
            stage: Stage::Textures,
            next: 0,
            part: 0,
            sky: None,
            placed: Vec::new(),
            unresolved: 0,
            layers: crate::modding::content::surfaces::start(),
        }
    }

    /// Runs steps until the budget is spent or it is `until`; true once everything is uploaded. The first step of a call
    /// always runs, so a step bigger than the budget still completes, one per call.
    pub fn advance(
        &mut self,
        renderer: &mut dyn RenderBackend,
        (budget, until): (usize, Instant),
        catalog: &PropCatalog,
        groups: &std::collections::HashMap<u16, u16>,
    ) -> bool {
        let mut spent = 0;
        while self.stage != Stage::Done {
            let cost = self.step_cost();
            // These two are much more work than their bytes tell, and get a frame of their own.
            let alone = cost > 0 && matches!(self.stage, Stage::Layers | Stage::GlobalSolids);
            if spent > 0 && (alone || spent + cost > budget || Instant::now() >= until) {
                return false;
            }
            spent += cost;
            self.step(renderer, catalog, groups);
            if alone {
                return false;
            }
        }
        true
    }

    /// The bytes the next step uploads. A stage with no set left costs nothing: its step only moves on.
    fn step_cost(&self) -> usize {
        match self.stage {
            Stage::Textures => self.pending.get(self.next).map_or(0, |data| {
                let part = self.texture_part(data);
                texture_upload_bytes(&data.textures[part.clone()], data.decoded.get(part).unwrap_or_default())
            }),
            Stage::Globals => texture_upload_bytes(&self.globals.textures[self.global_part()], &[]),
            Stage::Layers => usize::from(self.layers.is_some()),
            Stage::Meshes => {
                self.pending.get(self.next).map_or(0, |data| solid_upload_bytes(&data.solids[self.solid_part(data)]))
            }
            Stage::GlobalSolids => solid_upload_bytes(&self.globals.solids),
            Stage::Place => self.pending.get(self.next).map_or(0, |_| PLACE_COST),
            Stage::Done => 0,
        }
    }

    /// The next part of the textures of `data`.
    fn texture_part(&self, data: &SectionData) -> Range<usize> {
        let decoded = |i: usize| data.decoded.get(i).and_then(Option::as_ref).map(Vec::len);
        part_of(self.part, data.textures.len(), |i| decoded(i).unwrap_or(data.textures[i].data.len()))
    }

    /// The next part of the global textures.
    fn global_part(&self) -> Range<usize> {
        let textures = &self.globals.textures;
        part_of(self.part, textures.len(), |i| textures[i].data.len())
    }

    /// The next part of the models of `data`.
    fn solid_part(&self, data: &SectionData) -> Range<usize> {
        part_of(self.part, data.solids.len(), |i| solid_upload_bytes(&data.solids[i..=i]))
    }

    fn step(
        &mut self,
        renderer: &mut dyn RenderBackend,
        catalog: &PropCatalog,
        groups: &std::collections::HashMap<u16, u16>,
    ) {
        let empty = SectionResources::default();
        let _trace = blackbox_trace::scope(match self.stage {
            Stage::Textures => "World: shared textures",
            Stage::Globals => "World: global textures",
            Stage::Layers => "World: surface layers",
            Stage::Meshes => "World: shared models",
            Stage::GlobalSolids => "World: global models and sky",
            Stage::Place | Stage::Done => "World: place shared scenery",
        });
        match self.stage {
            Stage::Textures => {
                if let Some(data) = self.pending.get(self.next) {
                    let part = self.texture_part(data);
                    let decoded = data.decoded.get(part.clone()).unwrap_or_default();
                    self.shared.upload_streamed(renderer, &data.textures[part.clone()], decoded, &data.finer);
                    self.part = part.end;
                    if self.part < data.textures.len() {
                        return;
                    }
                }
                self.next_set(Stage::Globals);
            }
            Stage::Globals => {
                let part = self.global_part();
                let textures = &self.globals.textures[part.clone()];
                self.shared.upload_streamed(renderer, textures, &[], &self.globals.finer);
                self.part = part.end;
                if self.part == self.globals.textures.len() {
                    self.stage = Stage::Layers;
                    self.part = 0;
                }
            }
            Stage::Layers => {
                // Before any road material is made (`Stage::Meshes`): the asphalt detail field (`road_surface`).
                if let Some(field) = super::super::materials::road_surface::detail_field() {
                    renderer.set_surface_detail(field);
                }
                if let Some(Ok(Some(layers))) = self.layers.take().map(|loading| loading.join()) {
                    renderer.set_surface_layers(&layers);
                }
                let anims = std::mem::take(&mut self.globals.anims);
                self.shared.anims.extend(anims);
                let scrolls = std::mem::take(&mut self.globals.scrolls);
                self.shared.scrolls.extend(scrolls);
                self.shared.anims.extend(self.pending.iter().flat_map(|d| d.anims.iter().cloned()));
                self.shared.scrolls.extend(self.pending.iter().flat_map(|d| d.scrolls.iter().copied()));
                self.shared.emitters.extend(self.pending.iter().flat_map(|d| d.emitters.iter().cloned()));
                self.shared.pin_frames();
                self.stage = Stage::Meshes;
                self.next = 0;
            }
            Stage::Meshes => {
                if let Some(data) = self.pending.get(self.next) {
                    let part = self.solid_part(data);
                    self.shared.upload_solid_list(renderer, &data.solids[part.clone()], &empty, false);
                    self.part = part.end;
                    if self.part < data.solids.len() {
                        return;
                    }
                }
                if let Some(data) = self.pending.get_mut(self.next) {
                    self.shared.learn_spans(take_spans(data));
                }
                self.next_set(Stage::GlobalSolids);
            }
            Stage::GlobalSolids => {
                // The shared models of InGameA.bun (sky domes and the other SKY_* models); a stream solid of the
                // same name wins.
                self.shared.upload_solid_list(renderer, &self.globals.solids, &empty, true);
                self.shared.learn_spans(model_spans(&self.globals.solids));
                self.shared.marker_shapes = super::super::effects::entry_rings::shapes(&self.globals.solids);
                let solids = self.pending.iter().flat_map(|data| &data.solids).chain(&self.globals.solids);
                self.sky = Some(super::super::sky::Sky::upload(renderer, solids, &self.shared));
                self.stage = Stage::Place;
                self.next = 0;
            }
            Stage::Place => {
                if let Some(data) = self.pending.get_mut(self.next) {
                    self.unresolved += place_set(data, &mut self.shared, &mut self.placed, catalog, groups);
                }
                self.next_set(Stage::Done);
            }
            Stage::Done => {}
        }
    }

    /// Moves to the next set of a stage that goes set by set, and to `after` when the sets are done.
    fn next_set(&mut self, after: Stage) {
        self.next += 1;
        self.part = 0;
        if self.next < self.pending.len() {
            return;
        }
        self.stage = after;
        self.next = 0;
    }

    /// The finished upload. Only valid once [`SharedUpload::advance`] returned true.
    pub fn finish(self) -> SharedUploaded {
        SharedUploaded {
            shared: self.shared,
            sky: self.sky.unwrap_or_default(),
            placed: self.placed,
            unresolved: self.unresolved,
        }
    }

    /// Frees what is on the GPU so far, for a scene that leaves the window part way.
    pub fn release(self, renderer: &mut dyn RenderBackend) {
        self.shared.release(renderer);
        if let Some(mut sky) = self.sky {
            sky.release(renderer);
        }
    }
}

/// The things from `start` on, of `count`, that come to about [`PART_BYTES`]: at least one, if there is one.
pub(super) fn part_of(start: usize, count: usize, bytes: impl Fn(usize) -> usize) -> Range<usize> {
    let mut sum = 0;
    let end = (start..count).find(|&i| {
        let full = sum >= PART_BYTES;
        sum += bytes(i);
        full
    });
    start..end.unwrap_or(count)
}

/// Place the scenery of the shared set `data`: adds to `placed` and to the reflections of `shared`. Returns how many objects have no model.
pub(super) fn place_set(
    data: &mut SectionData,
    shared: &mut SectionResources,
    placed: &mut Vec<Placed>,
    catalog: &PropCatalog,
    groups: &std::collections::HashMap<u16, u16>,
) -> usize {
    let empty = SectionResources::default();
    let prepared = take_prepared(data, catalog, groups);
    let (objects, unresolved) = resolve_placed(&prepared.placed, shared, &empty);
    let uses = shared.uses_of(&prepared.placed, Vec::new());
    shared.texture_uses.extend(uses);
    let mut reflected = resolve_reflections(&prepared.reflections, shared, &empty);
    for reflected in &mut reflected {
        reflected.player_index = reflected.player_index.map(|i| i + placed.len());
    }
    shared.reflection_placed.extend(reflected);
    placed.extend(objects);
    unresolved
}

impl Residency {
    /// Takes the shared sets that have arrived to the GPU, as far as this frame's byte budget goes. Once all of them
    /// are up their placements are registered and the residency is ready for tiles.
    pub(super) fn finish_shared(&mut self, renderer: &mut dyn RenderBackend) {
        if self.shared_upload.is_none() {
            if self.shared_pending.len() < self.shared_total {
                return;
            }
            if !std::mem::replace(&mut self.shared_arrived, true) {
                return; // often the world's first frame, which has enough to do
            }
            let pending = std::mem::take(&mut self.shared_pending);
            let mut globals = std::mem::take(&mut self.globals);
            super::replace::add_textures(&mut globals);
            for data in &pending {
                self.shared_textures.note_base(&data.textures);
            }
            self.shared_textures.note_base(&globals.textures);
            self.shared_models.note_base(&pending, crate::modding::content::replace::active());
            self.shared_upload = Some(SharedUpload::new(pending, globals, self.texture_discard.unwrap_or(0)));
            return;
        }
        let Some(mut upload) = self.shared_upload.take() else { return };
        self.note_progress();
        let budget = self.upload_budget();
        let until = self.upload_until();
        if !upload.advance(renderer, (budget, until), &self.catalog, &self.override_groups) {
            self.shared_upload = Some(upload);
            return;
        }
        self.install_shared(renderer, upload.finish());
    }

    fn install_shared(&mut self, renderer: &mut dyn RenderBackend, uploaded: SharedUploaded) {
        let SharedUploaded { shared, sky, placed, unresolved } = uploaded;
        self.sky.release(renderer);
        self.sky = sky;
        self.unresolved += unresolved;
        log::info!("shared sets resident: {} models, {} textures", shared.meshes.len(), shared.materials.len());
        self.shared = shared;
        self.keep_shared_placed(placed);
        self.shared_ready = true;
        self.visual_revision = self.visual_revision.wrapping_add(1);
    }

    /// Make `placed` the objects of the shared sets, and tie the reflections in `shared` to them.
    pub(super) fn keep_shared_placed(&mut self, placed: Vec<Placed>) {
        self.shared_placed = placed;
        for (index, placed) in self.shared_placed.iter_mut().enumerate() {
            placed.key = keys::shared(index);
        }
        self.props.add_tile(usize::MAX, &mut self.shared_placed);
        for (index, reflected) in self.shared.reflection_placed.iter_mut().enumerate() {
            reflected.bind_player(&self.shared_placed, keys::shared(index | (1 << 31)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_set() -> SectionData {
        SectionData {
            index: 0,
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

    fn catalog() -> PropCatalog {
        PropCatalog::new(Vec::new(), &blackbox_attrib::Database::new())
    }

    fn later() -> Instant {
        Instant::now() + std::time::Duration::from_secs(60)
    }

    #[test]
    fn a_set_is_cut_into_parts_that_cover_it_once() {
        let parts = |bytes: &[usize]| {
            let mut parts = vec![part_of(0, bytes.len(), |i| bytes[i])];
            while parts.last().is_some_and(|part| part.end < bytes.len()) {
                let start = parts.last().map_or(0, |part| part.end);
                parts.push(part_of(start, bytes.len(), |i| bytes[i]));
            }
            parts
        };
        assert_eq!(parts(&[]), vec![0..0; 1]);
        assert_eq!(parts(&[PART_BYTES / 2; 5]), [0..2, 2..4, 4..5]);
        assert_eq!(parts(&[PART_BYTES * 9, 1, PART_BYTES * 9]), [0..1, 1..3], "a big one is a part of its own");
    }

    #[test]
    fn a_frame_without_time_left_does_one_step() {
        let mut renderer = crate::app::test_backend::NullBackend::new(crate::settings::test_caps::native());
        let (catalog, groups) = (catalog(), Default::default());
        let mut upload = SharedUpload::new(vec![empty_set(), empty_set(), empty_set()], GlobalTextures::default(), 0);
        let mut calls = 1;
        while !upload.advance(&mut renderer, (usize::MAX, Instant::now()), &catalog, &groups) {
            calls += 1;
        }
        assert_eq!(calls, 3, "one placement each");
    }

    #[test]
    fn a_small_budget_spreads_the_sets_over_several_calls() {
        let mut renderer = crate::app::test_backend::NullBackend::new(crate::settings::test_caps::native());
        let catalog = catalog();
        let groups = Default::default();
        let mut upload = SharedUpload::new(vec![empty_set(), empty_set(), empty_set()], GlobalTextures::default(), 0);
        // The sets cost nothing, so only the placements are charged: one per call at this budget.
        let mut calls = 0;
        while !upload.advance(&mut renderer, (PLACE_COST, later()), &catalog, &groups) {
            calls += 1;
            assert!(calls < 10, "the upload must finish");
        }
        assert!(calls >= 2, "three placement steps cannot fit one {PLACE_COST}-byte call");
        assert_eq!(upload.stage, Stage::Done);
    }

    #[test]
    fn a_big_budget_finishes_in_one_call() {
        let mut renderer = crate::app::test_backend::NullBackend::new(crate::settings::test_caps::native());
        let catalog = catalog();
        let groups = Default::default();
        let mut upload = SharedUpload::new(vec![empty_set(), empty_set()], GlobalTextures::default(), 0);
        assert!(upload.advance(&mut renderer, (usize::MAX, later()), &catalog, &groups));
        let uploaded = upload.finish();
        assert!(uploaded.placed.is_empty());
        assert_eq!(uploaded.unresolved, 0);
    }

    #[test]
    fn no_shared_sets_is_a_finished_upload() {
        let mut renderer = crate::app::test_backend::NullBackend::new(crate::settings::test_caps::native());
        let mut upload = SharedUpload::new(Vec::new(), GlobalTextures::default(), 0);
        assert!(upload.advance(&mut renderer, (0, later()), &catalog(), &Default::default()));
    }
}

//! Showing a change of the replaced models of the shared sets while the world is open (`docs/modding/api-replace.md`, "Models").
//!
//! The models of most props are in the **shared sets** (`V`, `X`, `Y`), which load once when the world opens. When the replacements in
//! effect change, the shared sets with a model they change are read again, which rewrites them the way the tiles are. Only the models
//! that came back different are uploaded; the rest, and all the textures (`shared_textures.rs`), stay as they are. The tiles that draw the changed models are
//! streamed again after that (`replace.rs`), and the old models are freed once no tile draws them.
//!
//! The sky and the marker shapes are made from the shared models when the world opens and follow at the next start.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use blackbox_gfx::{MeshHandle, RenderBackend};
use blackbox_solid::Solid;
use nfsmw_data::world::SectionData;

use super::shared_upload::place_set;
use super::*;
use crate::modding::content::replace::{Active, world_copy_base};

/// What a model is, cheaply: its sizes, its bounds, its textures and 64 vertices spread over it.
fn print(solid: &Solid) -> u64 {
    let step = (solid.vertices.len() / 64).max(1);
    let sizes = [solid.vertices.len(), solid.indices.len(), solid.groups.len(), usize::from(solid.flags)];
    let bounds = solid.bounds_min.into_iter().chain(solid.bounds_max).map(f32::to_bits);
    let sample = solid.vertices.iter().step_by(step);
    let sample = sample.flat_map(|vertex| vertex.position.into_iter().chain(vertex.uv).map(f32::to_bits));
    let words = sizes.into_iter().map(|size| size as u64);
    let words = words.chain(solid.texture_hashes.iter().chain(&solid.light_material_hashes).copied().map(u64::from));
    words
        .chain(bounds.chain(sample).map(u64::from))
        .fold(0xcbf2_9ce4_8422_2325, |hash, word| (hash ^ word).wrapping_mul(0x0100_0000_01b3))
}

/// The shared models, and what is under way to change them.
#[derive(Default)]
pub(super) struct SharedModels {
    /// What each model was when it was uploaded.
    prints: HashMap<u32, u64>,
    /// The solids of the game each shared set has a model of, by the hashes a replacement names them with.
    homes: HashMap<usize, HashSet<u32>>,
    /// The shared sets that place objects.
    placing: HashSet<usize>,
    /// The replacements the models that are uploaded were read with, and the ones they are read with now.
    base: Option<Arc<Active>>,
    next: Option<Arc<Active>>,
    /// The shared sets that were asked for again and are not here yet.
    waiting: HashSet<usize>,
    arrived: Vec<SectionData>,
    /// The replacements changed again while the sets were on their way.
    stale: bool,
    /// One of the sets could not be read.
    failed: bool,
    /// Models that were changed, until no tile draws them.
    retired: Vec<MeshHandle>,
    /// The changed models are up and nobody asked yet.
    changed: bool,
}

impl SharedModels {
    /// Remember the models of `sets` as they are uploaded, read with the replacements `read_with`.
    pub(super) fn note_base(&mut self, sets: &[SectionData], read_with: Option<Arc<Active>>) {
        self.base = read_with;
        let names = |solid: &Solid| {
            [Some(solid.name_hash), world_copy_base(&solid.name).map(blackbox_hash::bstring_hash)].into_iter().flatten()
        };
        self.homes = sets.iter().map(|set| (set.index, set.solids.iter().flat_map(names).collect())).collect();
        self.placing = sets.iter().filter(|set| !set.scenery.is_empty()).map(|set| set.index).collect();
        self.prints = sets.iter().flat_map(|set| &set.solids).map(|solid| (solid.name_hash, print(solid))).collect();
    }

    /// The shared sets to read again for the replacements `next`: the ones with a model it changes, and with them the ones that place
    /// objects, because all the objects are placed again.
    fn to_read(&self, next: Option<&Active>) -> HashSet<usize> {
        let changed = Active::changed_models(self.base.as_deref(), next);
        let homes = self.homes.iter().filter(|(_, models)| !models.is_disjoint(&changed));
        let mut sets: HashSet<usize> = homes.map(|(index, _)| *index).collect();
        if !sets.is_empty() {
            sets.extend(&self.placing);
        }
        sets
    }

    /// Take out of `set` the models that are not what is uploaded, and remember them as they are now.
    fn take_changed(&mut self, set: &mut SectionData) -> Vec<Solid> {
        let mut changed = Vec::new();
        for solid in std::mem::take(&mut set.solids) {
            let now = print(&solid);
            if self.prints.insert(solid.name_hash, now) != Some(now) {
                changed.push(solid);
            }
        }
        changed
    }
}

impl Residency {
    /// The replacements in effect changed to `active`: have the shared sets with a model that changes read again. Returns whether some
    /// are on their way, so that the tiles wait for them.
    pub(super) fn read_shared_models(&mut self, active: Option<Arc<Active>>) -> bool {
        if self.lockstep {
            return false;
        }
        self.shared_models.next = active;
        self.shared_models.stale = !self.shared_models.waiting.is_empty();
        self.shared_models.stale || self.request_shared_models()
    }

    fn request_shared_models(&mut self) -> bool {
        self.shared_models.failed = false;
        self.shared_models.waiting = self.shared_models.to_read(self.shared_models.next.as_deref());
        for index in &self.shared_models.waiting {
            self.streamer.request(*index);
        }
        if self.shared_models.waiting.is_empty() {
            self.shared_models.base = self.shared_models.next.take(); // no shared model is another one with these
            return false;
        }
        true
    }

    /// A shared set that was asked for again came, or could not be read (`None`).
    pub(super) fn receive_shared_again(&mut self, index: usize, data: Option<SectionData>) {
        if !self.shared_models.waiting.remove(&index) {
            return;
        }
        self.shared_models.failed |= data.is_none();
        self.shared_models.arrived.extend(data);
    }

    /// Runs every frame: when the shared sets are here again, uploads the models that changed and has the tiles streamed again. Frees
    /// the old models once the tiles are here.
    pub(super) fn advance_shared_models(&mut self, renderer: &mut dyn RenderBackend) {
        if !self.shared_models.waiting.is_empty() {
            return;
        }
        if self.shared_models.arrived.is_empty() && !self.shared_models.failed {
            if self.refresh.is_empty() {
                self.free_retired(renderer);
            }
            return;
        }
        let mut sets = std::mem::take(&mut self.shared_models.arrived);
        if std::mem::take(&mut self.shared_models.stale) {
            if !self.request_shared_models() {
                self.refresh_resident();
            }
            return;
        }
        if !std::mem::take(&mut self.shared_models.failed) {
            self.shared_models.base = self.shared_models.next.take();
            sets.sort_unstable_by_key(|set| set.index);
            self.change_shared_models(renderer, sets);
        }
        self.refresh_resident();
    }

    fn change_shared_models(&mut self, renderer: &mut dyn RenderBackend, mut sets: Vec<SectionData>) {
        let empty = SectionResources::default();
        let mut count = 0;
        for set in &mut sets {
            let changed = self.shared_models.take_changed(set);
            count += changed.len();
            // The upload frees a model it takes the place of, and the tiles still draw it.
            let old = changed.iter().filter_map(|solid| self.shared.meshes.remove_entry(&solid.name_hash));
            let old: Vec<_> = old.collect();
            self.shared.upload_solid_list(renderer, &changed, &empty, false);
            for (hash, mesh) in old {
                match self.shared.meshes.contains_key(&hash) {
                    true => self.shared_models.retired.push(mesh.0),
                    false => drop(self.shared.meshes.insert(hash, mesh)), // the new one could not be uploaded
                }
            }
        }
        log::info!("replacements: {count} shared models changed");
        if count == 0 {
            return;
        }
        for set in &mut sets {
            self.shared.learn_spans(take_spans(set));
        }
        self.shared.reflection_placed.clear();
        self.shared.texture_uses.clear();
        let mut placed = Vec::new();
        for set in &mut sets {
            place_set(set, &mut self.shared, &mut placed, &self.catalog, &self.override_groups);
        }
        self.keep_shared_placed(placed);
        self.shared.forget_places();
        self.shared_models.changed = true;
        self.visual_revision = self.visual_revision.wrapping_add(1);
    }

    fn free_retired(&mut self, renderer: &mut dyn RenderBackend) {
        for mesh in self.shared_models.retired.drain(..) {
            self.shared.free_mesh(renderer, mesh);
        }
    }

    /// Frees what is only here for the models under way, for a residency that is released.
    pub(super) fn release_shared_models(&mut self, renderer: &mut dyn RenderBackend) {
        self.free_retired(renderer);
        self.shared_models = SharedModels::default();
    }

    /// The map packs of mods that draw a model that was changed.
    pub(super) fn packs_with_retired(&self) -> Vec<usize> {
        let retired: HashSet<MeshHandle> = self.shared_models.retired.iter().copied().collect();
        let draws = |placed: &Placed| placed.lods.iter().flatten().any(|mesh| retired.contains(mesh));
        let packs = self.tiles.iter().filter(|(index, _)| self.is_mod(**index)).filter(|(_, state)| match state {
            TileState::Resident { placed, .. } => placed.iter().any(draws),
            TileState::Requested => false,
        });
        packs.map(|(index, _)| *index).collect()
    }

    /// Whether shared models changed since the last call: a mesh taken from them before that is gone.
    pub(in crate::scenes::world) fn take_shared_change(&mut self) -> bool {
        std::mem::take(&mut self.shared_models.changed)
    }
}

#[cfg(test)]
#[path = "shared_models_tests.rs"]
mod tests;

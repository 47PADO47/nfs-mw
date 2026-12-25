//! The replacements in effect: what the chosen sets, together, take the place of (`docs/specs/mod-content-replacement.md`).
//!
//! [`Active::build`] merges the loaded sets in the order the conflict rule gives (lowest priority first, then load order; the last
//! to name a target wins and the clash is kept for the report); each set was made ready once (`ready.rs`). The loader threads then call [`Active::apply`] on each section they parse.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use blackbox_hash::bstring_hash;
use blackbox_modding::content::{FitLimits, Place, ReplaceSet, ReplaceTarget, SwapFit, TextureAlpha};
use blackbox_scenery::ScenerySection;
use blackbox_solid::Solid;
use blackbox_tpk::Texture;
use nfsmw_data::world::{FinerLevels, Picture, SectionData};

use super::city::{City, Place as Where};
use super::clear::{self, Neighbours, Tally};
use super::fit::{Frame, Prepared, fit_site};
use super::ground::Terrain;
use super::ready::ReadySet;
use super::roads;
use super::settle::{Settled, Site};
use super::textures::TextureSlot;
use crate::scenes::culling::is_mirrored;
use crate::scenes::world::texture_stream;

/// What the name of a world-space copy of a solid has between the solid's name and the number of the copy
/// (`<NAME>_DEINST<n>_<tile>`).
const WORLD_COPY: &str = "_DEINST";

/// A set read from its files, ready to be merged.
pub struct LoadedSet {
    /// The mod that provides it, and where that mod is in the load order.
    pub owner: String,
    pub order: usize,
    pub set: Arc<ReplaceSet>,
    /// The solids of the set's geometry file.
    pub models: Vec<Solid>,
    /// The textures added to the world by this set (its pack's, and the `name = ...` entries), by the names the models use.
    pub added: Vec<Picture>,
    /// The textures this set replaces, by the hash of the game's texture.
    pub replaced: Vec<(u32, Arc<TextureSlot>)>,
}

/// Objects a set places in the world (`[[add]]`): they become map packs when a world opens (`adds.rs`).
pub struct Added {
    pub owner: String,
    pub set: String,
    /// The set's geometry file, a path of the install's layout.
    pub geometry: String,
    /// The names of the solids in it, in upper case.
    pub models: HashSet<String>,
    pub places: Vec<Place>,
}

/// A replacement model: made ready once, and how it is fitted.
#[derive(Clone)]
pub(super) struct Entry {
    pub(super) model: Arc<Prepared>,
    pub(super) fit: SwapFit,
    pub(super) limits: FitLimits,
}

/// What a fitted replacement is cached by: the replaced solid's name hash and the bits of its bounds. A solid of the game that
/// appears in many sections with the same bounds is fitted once. A city's own replacement of it is another one.
type Key = (Option<City>, u32, [u32; 6]);

/// The replacements in effect.
pub struct Active {
    models: HashMap<u32, Entry>,
    /// The models of the sets that hold in one city only; there they go before the others.
    pub(super) city_models: HashMap<(City, u32), Entry>,
    pub(super) fitted: Mutex<HashMap<Key, Arc<Solid>>>,
    /// Whether a set keeps its copies off the objects next to them (`[fit] clearance`), and what that has done so far.
    clearance: bool,
    cleared: Mutex<Tally>,
    /// Whether a set settles its world-space copies on the ground and off the roads (`[fit] settle`), and what that has done so far.
    settles: bool,
    settled: Mutex<Settled>,
    textures: HashMap<u32, Arc<TextureSlot>>,
    added: Vec<Picture>,
    objects: Vec<Added>,
    /// The sets in effect, in the order they were merged, and their names as `mod:set`.
    pub(super) ready: Vec<Arc<ReadySet>>,
    sets: Vec<String>,
    /// One line for every target two sets named, saying which won.
    conflicts: Vec<String>,
    /// Replaced textures whose winning picture declares its alpha the paint mask (`alpha = "paint"`).
    paint_alpha: HashSet<u32>,
    /// Road strips whose replacement names a texture of its set as its own shine map: strip hash to texture hash.
    shine: HashMap<u32, u32>,
}

/// The name of the solid a world-space copy was made of: `XT_CEDARM_1B_JG_00` for `XT_CEDARM_1B_JG_00_DEINST12_T5`. `None` for a
/// name that is not a copy's.
pub fn world_copy_base(name: &str) -> Option<&str> {
    let at = name.find(WORLD_COPY)?;
    let number = name[at + WORLD_COPY.len()..].chars().next()?;
    number.is_ascii_digit().then(|| &name[..at])
}

/// The name hashes of the solids that a mirrored instance of the sections draws (their instances carry the mirror flag).
fn mirrored_solids(sections: &[ScenerySection]) -> HashSet<u32> {
    let mut hashes = HashSet::new();
    for section in sections {
        for instance in section.instances.iter().filter(|instance| is_mirrored(instance.exclude_flags)) {
            let Some(info) = section.info_of(instance) else { continue };
            hashes.extend(info.solid_keys.iter().copied());
        }
    }
    hashes
}

/// The hash the game keys a target by.
pub fn target_hash(target: &ReplaceTarget) -> u32 {
    match target {
        ReplaceTarget::Name(name) => bstring_hash(name),
        ReplaceTarget::Hash(hash) => *hash,
    }
}

impl Active {
    /// Nothing replaced.
    pub fn empty() -> Self {
        Self {
            models: HashMap::new(),
            city_models: HashMap::new(),
            fitted: Mutex::new(HashMap::new()),
            clearance: false,
            cleared: Mutex::new(Tally::default()),
            settles: false,
            settled: Mutex::new(Settled::default()),
            textures: HashMap::new(),
            added: Vec::new(),
            objects: Vec::new(),
            ready: Vec::new(),
            sets: Vec::new(),
            conflicts: Vec::new(),
            paint_alpha: HashSet::new(),
            shine: HashMap::new(),
        }
    }

    /// The replacements of `loaded`, merged ([`ReadySet::of`], [`Active::merge`]).
    #[cfg(test)]
    pub fn build(loaded: Vec<LoadedSet>) -> Self {
        Self::merge(loaded.into_iter().map(|set| Arc::new(ReadySet::of(set))).collect())
    }

    /// The replacements of `ready`, merged.
    pub fn merge(mut ready: Vec<Arc<ReadySet>>) -> Self {
        ready.sort_by_key(|set| (set.set.priority, set.order, set.set.id.clone()));
        let mut active = Self::empty();
        let mut model_owner: HashMap<(Option<City>, u32), String> = HashMap::new();
        let mut texture_owner: HashMap<u32, String> = HashMap::new();
        let mut added: HashSet<u32> = HashSet::new();
        for input in &ready {
            let label = input.label();
            active.clearance |= !input.models.is_empty() && input.set.limits.clearance;
            active.settles |= !input.models.is_empty() && input.set.limits.settle;
            for (hash, entry) in &input.models {
                if let Some(earlier) = model_owner.insert((input.city, *hash), label.clone()) {
                    active.conflict("model", *hash, &label, &earlier);
                }
                match input.city {
                    Some(city) => active.city_models.insert((city, *hash), entry.clone()),
                    None => active.models.insert(*hash, entry.clone()),
                };
            }
            for (hash, slot) in &input.replaced {
                if let Some(earlier) = texture_owner.insert(*hash, label.clone()) {
                    active.conflict("texture", *hash, &label, &earlier);
                }
                active.textures.insert(*hash, slot.clone());
            }
            active.note_paint_alpha(&input.set);
            // Two sets of one mod may share a pack (the 2012 mod's trees and bushes): a texture of the same name is added once.
            let new = input.added.iter().filter(|picture| added.insert(picture.texture.name_hash));
            active.added.extend(new.cloned());
            if let (false, Some(geometry)) = (input.set.adds.is_empty(), &input.set.geometry) {
                active.objects.push(Added {
                    owner: input.owner.clone(),
                    set: input.set.id.clone(),
                    geometry: geometry.clone(),
                    models: input.names.clone(),
                    places: input.set.adds.clone(),
                });
            }
            active.sets.push(label);
        }
        active.ready = ready;
        active
    }

    /// The set `set` as it was made ready for these replacements, if they have it.
    pub fn ready(&self, set: &Arc<ReplaceSet>) -> Option<Arc<ReadySet>> {
        self.ready.iter().find(|ready| Arc::ptr_eq(&ready.set, set)).cloned()
    }

    /// The name hashes of the solids that a set replaces that is in one of `before` and `after` and not in the other.
    pub fn changed_models(before: Option<&Self>, after: Option<&Self>) -> HashSet<u32> {
        let sets = |active: Option<&Self>| active.map(|active| active.ready.clone()).unwrap_or_default();
        let (before, after) = (sets(before), sets(after));
        let missing = |set: &&Arc<ReadySet>, from: &[Arc<ReadySet>]| !from.iter().any(|other| Arc::ptr_eq(set, other));
        let changed = before.iter().filter(|set| missing(set, &after));
        let changed = changed.chain(after.iter().filter(|set| missing(set, &before)));
        changed.flat_map(|set| set.models.iter().map(|(hash, _)| *hash)).collect()
    }

    /// The textures of `set` that it replaces with a paint mask in alpha or with a shine map of their own; a later set's
    /// entry overrides an earlier one.
    fn note_paint_alpha(&mut self, set: &ReplaceSet) {
        for entry in &set.texture_entries {
            let Some(target) = &entry.replaces else { continue };
            let hash = target_hash(target);
            match &entry.shine {
                Some(name) => self.shine.insert(hash, bstring_hash(name)),
                None => self.shine.remove(&hash),
            };
            if entry.alpha == TextureAlpha::Paint {
                self.paint_alpha.insert(hash);
                continue;
            }
            self.paint_alpha.remove(&hash);
        }
    }

    /// Whether the replacement of texture `hash` declares its alpha the paint mask
    /// (`docs/specs/road-surface-detail.md`, "Paint mask channel").
    pub fn paints_alpha(&self, hash: u32) -> bool {
        self.paint_alpha.contains(&hash)
    }

    /// The texture the replacement of `hash` names as its shine map, if any.
    pub fn shine_of(&self, hash: u32) -> Option<u32> {
        self.shine.get(&hash).copied()
    }

    fn conflict(&mut self, what: &str, hash: u32, winner: &str, loser: &str) {
        self.conflicts.push(format!("{what} {hash:08X}: {winner} replaces what {loser} replaced, and wins"));
    }

    /// How many solids of the game the sets replace.
    pub fn swaps(&self) -> usize {
        self.models.len() + self.city_models.len()
    }

    /// How many textures of the game the sets replace.
    pub fn replaced_textures(&self) -> usize {
        self.textures.len()
    }

    /// What keeping the copies off the objects next to them has done to the sections loaded so far ([`Tally`]).
    #[cfg(test)]
    pub fn clearance(&self) -> Tally {
        self.cleared.lock().map(|tally| *tally).unwrap_or_default()
    }

    /// The name hashes of the textures the sets replace.
    pub fn replaced_hashes(&self) -> Vec<u32> {
        self.textures.keys().copied().collect()
    }

    /// The slot that replaces the texture with this name hash.
    pub fn slot(&self, hash: u32) -> Option<Arc<TextureSlot>> {
        self.textures.get(&hash).cloned()
    }

    /// The textures the sets add to the world. They are not copied into the sections the sets rewrite: the world puts them in the
    /// shared sets once, and every section's solids find them there.
    pub fn textures(&self) -> &[Picture] {
        &self.added
    }

    /// The objects the sets place in the world.
    pub fn objects(&self) -> &[Added] {
        &self.objects
    }

    /// The sets in effect, as `mod:set`.
    pub fn sets(&self) -> &[String] {
        &self.sets
    }

    /// One line for every target that two sets named.
    pub fn conflicts(&self) -> &[String] {
        &self.conflicts
    }

    /// What a loader thread runs on a section it has parsed: the models and the textures the sets replace.
    pub fn apply(&self, data: &mut SectionData) {
        if self.swaps() > 0 {
            if self.clearance {
                clear::note_solids(&data.solids);
            }
            self.apply_models(data);
        }
        self.replace_textures(&mut data.textures, data.shared.then_some(&mut data.finer));
    }

    /// Replace the textures of `textures` that a set replaces, by name hash. The textures of the shared sets stay loaded and come with
    /// `finer`, what they lack: the game's own is kept, so that it can be shown again, and a big picture may lack its finest levels too.
    pub fn replace_textures(&self, textures: &mut [Texture], mut finer: Option<&mut Vec<FinerLevels>>) {
        if self.textures.is_empty() {
            return;
        }
        for texture in textures {
            let Some(slot) = self.textures.get(&texture.name_hash) else { continue };
            let Some(mut new) = slot.replacement(texture) else { continue };
            if finer.is_none() || !texture_stream::may_coarsen(&texture.name, texture.name_hash) {
                match new.whole() {
                    Ok(whole) => new = Picture { texture: whole, finer: None },
                    Err(error) => {
                        log::warn!("replacements: the texture {} keeps the game's picture: {error}", texture.name);
                        continue;
                    }
                }
            }
            let new_texture = Arc::unwrap_or_clone(new.texture);
            let own = std::mem::replace(texture, new_texture);
            let Some(finer) = &mut finer else { continue };
            let lacks =
                finer.iter().position(|levels| levels.name_hash == own.name_hash).map(|at| finer.swap_remove(at));
            super::originals::note(Picture { texture: Arc::new(own), finer: lacks });
            finer.extend(new.finer);
        }
    }

    /// Replace the solids of a loaded section that a set has a model for: the game's own solids by name, and the world-space
    /// copies of them (`_DEINST` names) by the name of the solid they are a copy of. A solid whose model cannot be fitted keeps
    /// its own look (a warning says why).
    fn apply_models(&self, data: &mut SectionData) {
        let place = Where::of(data.index);
        let mut mirrored: Option<HashSet<u32>> = None;
        let near = self.neighbours(data, place);
        let terrain = self.terrain(data, place);
        let roads = self.settles.then(roads::roads).flatten();
        let site = Site { terrain: terrain.as_ref(), roads: roads.as_deref(), near: &near };
        // Both cities have the models of the shared sets under one name: there a city's own goes beside the game's.
        data.solids.extend(self.city_solids(&data.solids, place, &site).collect::<Vec<_>>());
        for solid in &mut data.solids {
            let Some((entry, world_copy)) = self.entry_for(solid, place) else { continue };
            let frame = match world_copy {
                false => Frame::Local,
                true => {
                    let set = mirrored.get_or_insert_with(|| mirrored_solids(&data.scenery));
                    Frame::World { mirrored: set.contains(&solid.name_hash) }
                }
            };
            let Some(replacement) = self.replacement(self.own_city(solid, place), entry, solid, frame, &site) else {
                continue;
            };
            *solid = replacement;
        }
    }

    /// The objects of the section that the copies of a set with clearance keep off (and whose tops hold up a settled tree); none when no
    /// set in effect asks for either or the section has no solid such a set replaces.
    fn neighbours(&self, data: &SectionData, place: Where) -> Neighbours {
        let clears = |entry: &Entry| entry.limits.clearance || entry.limits.settle;
        if !(self.clearance || self.settles)
            || !data.solids.iter().any(|solid| self.entry_for(solid, place).is_some_and(|(entry, _)| clears(entry)))
        {
            return Neighbours::none();
        }
        Neighbours::of_section(data, |hash| self.entry(hash, place).is_some_and(clears))
    }

    /// The ground of the section, when a set settles a world-space copy that it holds ([`Terrain::of_solids`]).
    fn terrain(&self, data: &SectionData, place: Where) -> Option<Terrain> {
        let settled = |solid: &Solid| {
            self.entry_for(solid, place).is_some_and(|(entry, world_copy)| world_copy && entry.limits.settle)
        };
        if !self.settles || !data.solids.iter().any(settled) {
            return None;
        }
        Terrain::of_solids(&data.solids)
    }

    /// The entry the game's solid `hash` is replaced by in `place`.
    fn entry(&self, hash: u32, place: Where) -> Option<&Entry> {
        let own = place.city.filter(|_| !place.shared).and_then(|city| self.city_models.get(&(city, hash)));
        own.or_else(|| self.models.get(&hash))
    }

    /// The entry that replaces `solid`, and whether the solid is a world-space copy of the one the entry is listed under.
    fn entry_for(&self, solid: &Solid, place: Where) -> Option<(&Entry, bool)> {
        if let Some(entry) = self.entry(solid.name_hash, place) {
            return Some((entry, false));
        }
        let base = world_copy_base(&solid.name)?;
        let entry = self.entry(bstring_hash(base), place)?;
        Some((entry, true))
    }

    /// The fitted replacement of `stock`. A local solid is cached by its bounds (the game uses one solid in many places with the
    /// same bounds); a world copy is its own, so it is fitted every time and nothing of it is kept.
    pub(super) fn replacement(
        &self,
        city: Option<City>,
        entry: &Entry,
        stock: &Solid,
        frame: Frame,
        site: &Site,
    ) -> Option<Solid> {
        // A solid that keeps off the objects next to it is fitted to this section's, so it is not shared with the others.
        if frame != Frame::Local || (entry.limits.clearance && !site.near.is_empty()) {
            return self.fit_now(entry, stock, frame, site);
        }
        let bits = |v: [f32; 3]| v.map(f32::to_bits);
        let [a, b, c] = bits(stock.bounds_min);
        let [d, e, f] = bits(stock.bounds_max);
        let key = (city, stock.name_hash, [a, b, c, d, e, f]);
        if let Some(found) = self.fitted.lock().ok().and_then(|cache| cache.get(&key).cloned()) {
            return Some((*found).clone());
        }
        let solid = self.fit_now(entry, stock, frame, site)?;
        if let Ok(mut cache) = self.fitted.lock() {
            cache.insert(key, Arc::new(solid.clone()));
        }
        Some(solid)
    }

    /// The replacement of `stock`, or `None` when the solid keeps the game's own model: the model cannot be fitted into its
    /// footprint within the limits (that is the rule, not an error), or the result cannot be made (a warning says why).
    fn fit_now(&self, entry: &Entry, stock: &Solid, frame: Frame, site: &Site) -> Option<Solid> {
        match fit_site(&entry.model, stock, entry.fit, frame, &entry.limits, site) {
            Ok((solid, tally, settled)) => {
                if let Ok(mut total) = self.cleared.lock() {
                    total.merge(tally);
                }
                if let Ok(mut total) = self.settled.lock() {
                    total.merge(settled);
                }
                solid
            }
            Err(error) => {
                log::warn!("replacements: {} keeps its own model: {error:#}", stock.name);
                None
            }
        }
    }
}

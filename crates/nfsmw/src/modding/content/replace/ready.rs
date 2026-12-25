//! One set made ready to be merged: its models prepared, its textures shared. The replacements in effect keep the sets they are made of,
//! so a set that stays in effect when another comes or goes is not read from its files again ([`Active::ready`]).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use blackbox_hash::bstring_hash;
use blackbox_modding::content::ReplaceSet;
use blackbox_solid::Solid;
use blackbox_tpk::Texture;

use super::active::{Entry, LoadedSet, target_hash};
use super::city::City;
use super::fit::Prepared;
use super::textures::TextureSlot;

/// A set ready to be merged.
pub struct ReadySet {
    /// The mod that provides it, and where that mod is in the load order.
    pub owner: String,
    pub order: usize,
    pub set: Arc<ReplaceSet>,
    /// The city it holds in, when not in both.
    pub(super) city: Option<City>,
    /// The model for each solid of the game it replaces, by the solid's name hash.
    pub(super) models: Vec<(u32, Entry)>,
    /// The textures it adds to the world.
    pub(super) added: Vec<Arc<Texture>>,
    /// The textures it replaces, by the hash of the game's texture.
    pub(super) replaced: Vec<(u32, Arc<TextureSlot>)>,
    /// The names of the solids in its geometry file, in upper case.
    pub(super) names: HashSet<String>,
}

impl ReadySet {
    /// Make `input` ready. A model that is not in its set's geometry file, uses a texture the set's pack does not have, or cannot be made
    /// ready is left out with a warning; the rest of the set stands.
    pub fn of(input: LoadedSet) -> Self {
        let models = models(&input);
        Self {
            owner: input.owner,
            order: input.order,
            city: input.set.city.as_deref().and_then(City::named),
            set: input.set,
            models,
            added: input.added.into_iter().map(Arc::new).collect(),
            replaced: input.replaced,
            names: input.models.iter().map(|model| model.name.to_ascii_uppercase()).collect(),
        }
    }

    /// `mod:set`.
    pub fn label(&self) -> String {
        format!("{}:{}", self.owner, self.set.id)
    }
}

fn models(input: &LoadedSet) -> Vec<(u32, Entry)> {
    let set = &input.set;
    let label = format!("{}:{}", input.owner, set.id);
    let by_name: HashMap<u32, &Solid> = input.models.iter().map(|model| (bstring_hash(&model.name), model)).collect();
    let provided: HashSet<u32> = input.added.iter().map(|texture| texture.name_hash).collect();
    let mut prepared: HashMap<u32, Option<Arc<Prepared>>> = HashMap::new();
    let mut models = Vec::new();
    for entry in &set.models {
        let model_hash = bstring_hash(&entry.model);
        let Some(model) = by_name.get(&model_hash) else {
            log::warn!(
                "replacements: {label}: the model {} is not in {}",
                entry.model,
                set.geometry.as_deref().unwrap_or("the set")
            );
            continue;
        };
        let missing = model.texture_hashes.iter().any(|hash| !provided.contains(hash));
        if missing && set.textures.is_some() {
            log::warn!(
                "replacements: {label}: the model {} uses a texture that is not in {}",
                entry.model,
                set.textures.as_deref().unwrap_or("")
            );
            continue;
        }
        let ready = prepared.entry(model_hash).or_insert_with(|| match Prepared::new(model) {
            Ok(ready) => Some(Arc::new(ready)),
            Err(error) => {
                log::warn!("replacements: {label}: {error:#}");
                None
            }
        });
        let Some(ready) = ready.clone() else { continue };
        let made = Entry { model: ready, fit: entry.fit, limits: set.limits };
        models.extend(entry.targets.iter().map(|target| (target_hash(target), made.clone())));
    }
    models
}

#[cfg(test)]
#[path = "ready_tests.rs"]
mod tests;

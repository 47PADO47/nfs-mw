//! What the previews of one garage session share. Every part or colour the player tries rebuilds the car, often twice
//! (the driven car and the shop's showroom car); most of those rebuilds keep the vinyl the car already wears. The
//! composed vinyl layer is the costly part of a rebuild (a 4K vinyl decodes and blends 16 million pixels from two
//! textures), so the session keeps the last one and a rebuild with the same vinyl, colours and artwork files reuses it.
//!
//! The cache holds one layer: it is bounded by the largest vinyl, and it is freed with the session that owns it.

use std::sync::{Arc, Mutex, PoisonError};

use anyhow::Result;
use blackbox_tpk::Texture;
use game_install::GameDir;

use super::customization::Selection;
use super::{CarModel, LoadOptions};
use crate::files::{FileStamp, stamp};

/// Rebuilds of one car shared by a garage session: hand the same cache to each load of the session, and drop it when the
/// session ends. Clones share the cache. A load through the cache returns the same model a load without it returns.
#[derive(Clone, Default)]
pub struct PreviewCache {
    layer: Arc<Mutex<Option<KeptLayer>>>,
}

/// The composed layer the cache keeps, with what it was made from.
type KeptLayer = (LayerKey, Arc<Texture>);

/// What a composed vinyl layer is made from: the car's artwork files as they are now, the vinyl part and its colours.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LayerKey {
    folder: String,
    files: [FileStamp; 2],
    part: u32,
    remap: usize,
    colors: [[u8; 3]; 3],
}

impl LayerKey {
    pub(super) fn new(dir: &GameDir, folder: &str, part: u32, remap: usize, colors: [[u8; 3]; 3]) -> Self {
        let files = ["VINYLS.BIN", "PREVINYL.BIN"].map(|file| stamp(dir, &format!("CARS/{folder}/{file}")));
        Self { folder: folder.to_owned(), files, part, remap, colors }
    }
}

impl PreviewCache {
    /// [`load_customized_driving`](super::load_customized_driving) through this cache.
    pub fn load_driving(
        &self,
        dir: &GameDir,
        car: &str,
        options: &LoadOptions,
        customization: &Selection,
    ) -> Result<CarModel> {
        super::load_with(dir, car, options, customization, true, Some(self))
    }

    /// [`load_customized`](super::load_customized) through this cache.
    pub fn load(&self, dir: &GameDir, car: &str, options: &LoadOptions, customization: &Selection) -> Result<CarModel> {
        super::load_with(dir, car, options, customization, false, Some(self))
    }

    /// The layer kept for `key`, if it is the one kept.
    pub(super) fn layer(&self, key: &LayerKey) -> Option<Arc<Texture>> {
        let kept = self.layer.lock().unwrap_or_else(PoisonError::into_inner);
        kept.as_ref().filter(|(kept, _)| kept == key).map(|(_, layer)| Arc::clone(layer))
    }

    /// Keep `layer` for `key`, in place of the layer kept before.
    pub(super) fn keep_layer(&self, key: LayerKey, layer: Arc<Texture>) {
        *self.layer.lock().unwrap_or_else(PoisonError::into_inner) = Some((key, layer));
    }
}

#[cfg(test)]
#[path = "preview_cache_tests.rs"]
mod tests;

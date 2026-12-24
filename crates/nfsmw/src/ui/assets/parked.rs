//! Pictures whose pixels stay in their file until they are shown. The rivals' portraits and the pictures of the loading tips are each on
//! the screen for a moment, and with high-definition artwork they are hundreds of megabytes together.

use std::collections::HashMap;

use blackbox_tpk::Texture;
use game_install::GameDir;

use super::load::{Textures, read_wanted};

/// A picture smaller than this, in bytes, is kept.
const KEPT: usize = 128 * 1024;

/// The files that parked pictures are read from again.
#[derive(Default)]
pub(super) struct Parked {
    dir: Option<GameDir>,
    files: HashMap<u32, &'static str>,
}

impl Parked {
    pub fn new(dir: &GameDir) -> Self {
        Self { dir: Some(dir.clone()), files: HashMap::new() }
    }

    /// Let go of the pixels of the big ones of `textures`, which were read from the file `rel`. Their sizes and states stay.
    pub fn park(&mut self, rel: &'static str, textures: &mut Textures) {
        for texture in textures.values_mut().filter(|texture| texture.data.len() >= KEPT) {
            texture.data = Vec::new();
            self.files.insert(texture.name_hash, rel);
        }
    }

    /// The parked picture `hash`, read now; `None` for one that is not parked.
    pub fn read(&self, hash: u32) -> Option<Texture> {
        let (dir, rel) = (self.dir.as_ref()?, self.files.get(&hash)?);
        match read_wanted(dir, rel, |wanted| wanted == hash) {
            Ok(textures) => textures.into_iter().next(),
            Err(error) => {
                log::warn!("{rel}: {error:#}");
                None
            }
        }
    }
}

#[cfg(test)]
#[path = "parked_tests.rs"]
mod tests;

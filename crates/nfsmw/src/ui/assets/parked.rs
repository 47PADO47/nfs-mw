//! Pictures whose pixels stay in their file until they are shown. The rivals' portraits and the pictures of the loading tips are each on
//! the screen for a moment, and with high-definition artwork they are hundreds of megabytes together.

use std::collections::HashMap;

use blackbox_feng::fe_hash_upper;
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
    /// Full portrait key to the two sizes used by the Blacklist (row and selected card).
    portraits: HashMap<u32, [u32; 2]>,
}

impl Parked {
    pub fn new(dir: &GameDir) -> Self {
        Self { dir: Some(dir.clone()), ..Self::default() }
    }

    /// Let go of the pixels of the big ones of `textures`, which were read from the file `rel`. Their sizes and states stay.
    pub fn park(&mut self, rel: &'static str, textures: &mut Textures) {
        let mut previews = Vec::new();
        for texture in textures.values_mut().filter(|texture| texture.data.len() >= KEPT) {
            let data = std::mem::take(&mut texture.data);
            if rel == super::RIVALS_FILE && is_portrait(&texture.name) {
                // Clone only the header. The pack's pixels are already on this loader thread.
                let full = Texture { data, ..texture.clone() };
                let keys = [128, 1024].map(|side| {
                    let Some(preview) = portrait_mip(&full, texture, side) else { return texture.name_hash };
                    let key = preview.name_hash;
                    previews.push((key, preview));
                    key
                });
                self.portraits.insert(texture.name_hash, keys);
            }
            self.files.insert(texture.name_hash, rel);
        }
        textures.extend(previews);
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

impl super::UiAssets {
    /// Only the selected row also draws a large card. Other screens still request the original picture.
    pub(crate) fn blacklist_portrait(&self, hash: u32, selected: bool) -> u32 {
        self.parked.portraits.get(&hash).map_or(hash, |keys| keys[usize::from(selected)])
    }
}

fn is_portrait(name: &str) -> bool {
    name.strip_prefix("RIVAL_").is_some_and(|rank| rank.len() == 2 && rank.bytes().all(|b| b.is_ascii_digit()))
}

/// Keep one authored mip per size, at most 1 MiB per card. A mod without a suitable mip keeps the full-file path.
fn portrait_mip(full: &Texture, header: &Texture, side: u32) -> Option<Texture> {
    let level = (0..full.mip_levels.min(32)).find(|&level| full.width.max(full.height) >> level <= side)?;
    let data = full.mip(level)?;
    if data.is_empty() || data.len() > 1024 * 1024 {
        return None;
    }
    let name = format!("LIST_{}_{side}", full.name);
    Some(Texture {
        name_hash: fe_hash_upper(&name),
        name,
        width: (full.width >> level).max(1),
        height: (full.height >> level).max(1),
        mip_levels: 1,
        data: data.to_vec(),
        ..header.clone()
    })
}

#[cfg(test)]
#[path = "parked_tests.rs"]
mod tests;

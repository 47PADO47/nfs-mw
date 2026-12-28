//! A texture that stays loaded, as a mod's pictures do: its finest levels are left in the file it came from when they can be read from
//! there again (`docs/texture-streaming.md`).

use std::fs::File;
use std::io::Result;
use std::path::Path;
use std::sync::Arc;

use blackbox_tpk::Texture;

use super::coarse::{FinerLevels, Source, cut, skipped, stored_plain};

/// A texture, without its finest levels when `finer` says where they are.
#[derive(Clone)]
pub struct Picture {
    pub texture: Arc<Texture>,
    pub finer: Option<FinerLevels>,
}

impl From<Texture> for Picture {
    /// The whole texture.
    fn from(texture: Texture) -> Self {
        Self { texture: Arc::new(texture), finer: None }
    }
}

impl Picture {
    /// `texture`, made from the bytes `read` of the file `path`, without the finest levels if it is big. They are read from the file
    /// again when they are in it as they are; else the whole texture stays in memory.
    pub fn coarse(texture: Texture, path: Option<&Path>, read: &[u8]) -> Self {
        let whole = Arc::new(texture);
        let on_disk = |path: &&Path| std::fs::metadata(path).is_ok_and(|file| file.len() == read.len() as u64);
        let source = match path.filter(on_disk).filter(|_| read.ends_with(&whole.data)) {
            Some(path) => Source::File { path: path.into(), offset: (read.len() - whole.data.len()) as u64 },
            None => Source::Memory(whole.clone(), 0),
        };
        match cut(&whole, source) {
            Some((texture, finer)) => Self { texture: Arc::new(texture), finer: Some(finer) },
            None => Self { texture: whole, finer: None },
        }
    }

    /// The texture with all its levels. Reads the file they are in, if they are in one.
    pub fn whole(&self) -> Result<Arc<Texture>> {
        let Some(finer) = &self.finer else { return Ok(self.texture.clone()) };
        let mut data = finer.read()?;
        data.extend_from_slice(&self.texture.data);
        Ok(Arc::new(Texture {
            data,
            width: finer.width,
            height: finer.height,
            mip_levels: self.texture.mip_levels + finer.levels,
            ..Texture::clone(&self.texture)
        }))
    }

    /// The same picture as another texture: `change` gives it its name, its hash and its state.
    pub fn renamed(&self, change: impl FnOnce(&mut Texture)) -> Self {
        let mut texture = Texture::clone(&self.texture);
        change(&mut texture);
        let mut finer = self.finer.clone();
        if let Some(finer) = &mut finer {
            finer.name_hash = texture.name_hash;
        }
        Self { texture: Arc::new(texture), finer }
    }
}

/// The textures of the texture pack file `path`, the big ones that `may` accepts by name without their finest levels. `None` when the
/// file is not built so that this can be done: it must then be read whole.
pub fn read_pictures(path: &Path, may: &dyn Fn(&str) -> bool) -> anyhow::Result<Option<Vec<Picture>>> {
    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    if !stored_plain(&mut file, 0..len)? {
        return Ok(None);
    }
    let path: Arc<Path> = path.into();
    // Of two textures with one hash the levels could not be told apart.
    let seen = std::cell::RefCell::new(std::collections::HashSet::new());
    let (packs, left_out) = blackbox_tpk::read_texture_packs_coarse(&mut file, 0..len, |shape| {
        match seen.borrow_mut().insert(shape.name_hash) && may(shape.name) {
            true => skipped(shape),
            false => 0,
        }
    })?;
    let mut left_out: std::collections::HashMap<u32, _> =
        left_out.into_iter().map(|rest| (rest.name_hash, rest)).collect();
    let picture = |texture: Texture| {
        let finer = left_out.remove(&texture.name_hash).map(|rest| FinerLevels::of(&rest, texture.format, &path));
        Picture { texture: Arc::new(texture), finer }
    };
    Ok(Some(packs.into_iter().flat_map(|pack| pack.textures).map(picture).collect()))
}

#[cfg(test)]
#[path = "picture_tests.rs"]
mod tests;

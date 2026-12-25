//! Mods' PNG pictures as the textures they were made into, kept on disk (`docs/modding/api-replace.md`, "Prepared pictures").
//!
//! Compressing a picture takes far longer than reading the result back. An entry is found by a hash of the picture file's bytes, the
//! options that shape the texture and [`PREPARATION`], so a change to any of them makes a new one. Nothing depends on the cache: without
//! a folder, or with one that cannot be used, every picture is prepared as it is needed.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::Result;
use blackbox_modding::content::TextureConvert;
use blackbox_tpk::{AlphaUsage, PixelFormat, Texture, TextureSource, mip_level_size};
use save_store::{CacheKey, FileCache};
use sha2::{Digest, Sha256};

/// Which preparation the entries come from. **Raise it with every change to the texture a picture becomes** (decoding, halving,
/// compressing, or the layout of an entry): the test `the_preparation_is_the_one_the_entries_are_marked_with` fails on such a change.
const PREPARATION: u32 = 1;
/// The most the folder holds, in bytes. A texture takes as much as in video memory: a 2048 by 2048 one 2.7 MB, or 5.3 MB with alpha.
const LIMIT: u64 = 512 << 20;
/// Width, height and level count, then a byte for the format and one for the alpha mode. They stand behind the pixels, which are then
/// taken over without a copy.
const TAIL: usize = 14;

static KEPT: OnceLock<FileCache> = OnceLock::new();
/// Set by the first entry that could not be written: a full or read-only disk is not tried again for every picture.
static GAVE_UP: AtomicBool = AtomicBool::new(false);

/// Keep prepared pictures in `dir` from now on. Until this is called none are kept.
pub(crate) fn keep_in(dir: PathBuf) {
    // The first folder counts: the game names one, when it starts.
    let _ = KEPT.set(FileCache::new(dir, LIMIT));
}

/// The texture called `name` that `prepare` makes of the picture file `bytes` with these options: from the cache when it was made before.
pub(super) fn or_prepare(
    name: &str,
    bytes: &[u8],
    convert: TextureConvert,
    max_size: Option<u32>,
    prepare: impl FnOnce() -> Result<Texture>,
) -> Result<Texture> {
    let Some(cache) = KEPT.get() else { return prepare() };
    let key = key(PREPARATION, bytes, convert, max_size);
    if let Some(texture) = load(cache, &key, name) {
        return Ok(texture);
    }
    let texture = prepare()?;
    if !GAVE_UP.load(Ordering::Relaxed)
        && let Err(error) = store(cache, &key, &texture)
        && !GAVE_UP.swap(true, Ordering::Relaxed)
    {
        log::info!("prepared pictures are not kept, so the next start prepares them again: {error}");
    }
    Ok(texture)
}

fn key(preparation: u32, bytes: &[u8], convert: TextureConvert, max_size: Option<u32>) -> CacheKey {
    let convert = match convert {
        TextureConvert::Auto => 0u8,
        TextureConvert::Bc1 => 1,
        TextureConvert::Bc3 => 2,
        TextureConvert::Rgba8 => 3,
    };
    let mut hasher = Sha256::new();
    hasher.update(preparation.to_le_bytes());
    hasher.update([convert, u8::from(max_size.is_some())]);
    hasher.update(max_size.unwrap_or(0).to_le_bytes());
    hasher.update(bytes);
    hasher.finalize().into()
}

/// Store a texture made from a PNG. One with anything else than an entry describes is left out.
fn store(cache: &FileCache, key: &CacheKey, texture: &Texture) -> std::io::Result<()> {
    let format = match texture.format {
        PixelFormat::Dxt1 => 0u8,
        PixelFormat::Dxt5 => 1,
        PixelFormat::Argb8888 => 2,
        _ => return Ok(()),
    };
    let alpha = match texture.alpha_usage {
        AlphaUsage::None => 0u8,
        AlphaUsage::Modulated => 1,
        _ => return Ok(()),
    };
    let mut tail = Vec::with_capacity(TAIL);
    for number in [texture.width, texture.height, texture.mip_levels] {
        tail.extend_from_slice(&number.to_le_bytes());
    }
    tail.extend_from_slice(&[format, alpha]);
    cache.put(key, &[&texture.data, &tail])
}

/// The texture stored under `key`, called `name`. `None` when there is none, or it is not one [`store`] writes.
fn load(cache: &FileCache, key: &CacheKey, name: &str) -> Option<Texture> {
    let mut data = cache.get(key)?;
    let pixels = data.len().checked_sub(TAIL)?;
    let tail: [u8; TAIL] = data[pixels..].try_into().ok()?;
    data.truncate(pixels);
    let number = |at: usize| u32::from_le_bytes([tail[at], tail[at + 1], tail[at + 2], tail[at + 3]]);
    let (width, height, mips) = (number(0), number(4), number(8));
    let format = match tail[12] {
        0 => PixelFormat::Dxt1,
        1 => PixelFormat::Dxt5,
        2 => PixelFormat::Argb8888,
        _ => return None,
    };
    let expected: usize = (0..mips.min(u32::BITS)).map(|level| mip_level_size(format, width, height, level)).sum();
    if expected != pixels {
        return None;
    }
    let mut source = TextureSource::new(name, width, height, format, mips, data);
    source.alpha_usage = if tail[13] == 1 { AlphaUsage::Modulated } else { AlphaUsage::None };
    Some(source.into_texture())
}

#[cfg(test)]
#[path = "prepared_tests.rs"]
mod tests;

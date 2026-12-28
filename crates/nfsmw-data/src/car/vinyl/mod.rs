//! Fixed-UV bitmap vinyls. No placement, scale or rotation editor is involved.
use std::collections::{HashMap, HashSet};
use std::num::NonZeroUsize;
use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use blackbox_carparts::{CarTypeInfo, Part};
use blackbox_hash::bstring_hash;
use blackbox_tpk::Texture;
use game_install::GameDir;

use super::preview_cache::{LayerKey, PreviewCache};
use super::{CarModel, CarTables, Slots, slot};

mod compose;
pub(super) use compose::compose;

pub(super) const LAYER: &str = "__GARAGE_VINYL";
/// Threads that look through a car's vinyl artwork together.
const MAX_READERS: usize = 6;

fn names(t: &CarTables, car: &CarTypeInfo, part: &Part) -> (String, String) {
    let name = format!("{}_{}", car.base_model_name, t.parts.name(part));
    (name.clone(), format!("{name}_MASK"))
}

/// The files of a car that hold vinyl artwork; the first one with a texture gives it.
const FILES: [&str; 2] = ["VINYLS.BIN", "PREVINYL.BIN"];

/// The vinyl artwork of `folder`, from the car's own `VINYLS.BIN` and `PREVINYL.BIN`. The artwork is drawn over the
/// paint texture, so it is authored in the layout of the car's own paint surfaces. Only the wanted textures are read
/// from the files (a replaced `VINYLS.BIN` can hold hundreds of megabytes of 4K artwork).
pub(super) fn textures(dir: &GameDir, folder: &str, wanted: &HashSet<u32>) -> Result<HashMap<u32, Texture>> {
    let mut found = HashMap::new();
    for file in FILES {
        let path = format!("CARS/{folder}/{file}");
        if !dir.exists(&path) {
            continue;
        }
        let packs = crate::read_wanted_textures(dir, &path, |h| wanted.contains(&h))?;
        for texture in packs.into_iter().flat_map(|pack| pack.textures) {
            found.entry(texture.name_hash).or_insert(texture);
        }
    }
    Ok(found)
}

/// Only offer installed bitmap/mask pairs with supported color weights and matching dimensions.
pub(super) fn available(dir: &GameDir, folder: &str, t: &CarTables, car: &CarTypeInfo) -> Result<HashSet<u32>> {
    if !car.skinnable {
        return Ok(HashSet::new());
    }
    let parts: Vec<_> = t
        .parts
        .parts()
        .iter()
        .filter(|p| p.part_id == 79 && t.parts.attribute(p, "NUMREMAPCOLOURS").unwrap_or(0) <= 3)
        .collect();
    let readers = std::thread::available_parallelism().map_or(1, NonZeroUsize::get).min(MAX_READERS);
    let share = parts.len().div_ceil(readers).max(1);
    std::thread::scope(|scope| {
        let workers: Vec<_> =
            parts.chunks(share).map(|parts| scope.spawn(move || offered(dir, folder, t, car, parts))).collect();
        let mut hashes = HashSet::new();
        for worker in workers {
            hashes.extend(worker.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))?);
        }
        Ok(hashes)
    })
}

/// The ones of `parts` whose artwork is installed and usable. A picture has to be decompressed to see what it is, and
/// all of a car's artwork can be more than a gigabyte: each is dropped once seen, and [`available`] shares the parts
/// out to threads.
fn offered(dir: &GameDir, folder: &str, t: &CarTables, car: &CarTypeInfo, parts: &[&Part]) -> Result<Vec<u32>> {
    let hashes = |part: &Part| {
        let (artwork, mask) = names(t, car, part);
        [bstring_hash(&artwork), bstring_hash(&mask)]
    };
    let wanted: HashSet<u32> = parts.iter().flat_map(|part| hashes(part)).collect();
    // The size of each picture, `None` for one that cannot be drawn.
    let mut sizes: HashMap<u32, Option<(u32, u32)>> = HashMap::new();
    for file in FILES {
        let path = format!("CARS/{folder}/{file}");
        if !dir.exists(&path) {
            continue;
        }
        crate::visit_wanted_textures(
            dir,
            &path,
            |hash| wanted.contains(&hash),
            |texture| {
                let size = compose::decodable(&texture).then_some((texture.width, texture.height));
                sizes.entry(texture.name_hash).or_insert(size);
            },
        )?;
    }
    let usable = |part: &&&Part| {
        let [artwork, mask] = hashes(part).map(|hash| sizes.get(&hash).copied().flatten());
        artwork.is_some() && artwork == mask
    };
    Ok(parts.iter().filter(usable).map(|part| part.name_hash).collect())
}

/// Where a car's vinyl artwork comes from: the install, the car folder, and the garage session's cache if there is one.
pub(super) struct Artwork<'a> {
    pub dir: &'a GameDir,
    pub folder: &'a str,
    pub cache: Option<&'a PreviewCache>,
}

pub(super) fn apply(
    artwork: &Artwork,
    t: &CarTables,
    car: &CarTypeInfo,
    slots: &Slots,
    selection: &super::customization::Selection,
    model: &mut CarModel,
) -> Result<()> {
    let Artwork { dir, folder, cache } = *artwork;
    let Some(part) = slots[slot::VINYL_LAYER] else {
        return Ok(());
    };
    ensure!(model.paintable, "this car has a fixed livery");
    let colors: [[u8; 3]; 3] = std::array::from_fn(|i| {
        selection.vinyl_colors[i]
            .unwrap_or_else(|| slots[79 + i].map(|p| super::Paint::of(t, &p).rgb).unwrap_or([255; 3]))
    });
    let remap = t.parts.attribute(&part, "NUMREMAPCOLOURS").unwrap_or(0) as usize;
    let key = cache.map(|_| LayerKey::new(dir, folder, part.name_hash, remap, colors));
    let cached = cache.zip(key.as_ref()).and_then(|(cache, key)| cache.layer(key));
    let layer = match cached {
        Some(layer) => layer,
        None => {
            let layer = Arc::new(layer(dir, folder, t, car, &part, remap, colors)?);
            if let Some((cache, key)) = cache.zip(key) {
                cache.keep_layer(key, Arc::clone(&layer));
            }
            layer
        }
    };
    drape(model, layer)
}

/// The vinyl layer of `part`, from the car's artwork.
fn layer(
    dir: &GameDir,
    folder: &str,
    t: &CarTables,
    car: &CarTypeInfo,
    part: &Part,
    remap: usize,
    colors: [[u8; 3]; 3],
) -> Result<Texture> {
    let [name, mask] = <[String; 2]>::from(names(t, car, part)).map(|name| bstring_hash(&name));
    // The bitmap and the mask are read (and inflated) side by side.
    let (bitmaps, masks) = {
        let _trace = blackbox_trace::scope("Vinyl: read artwork");
        std::thread::scope(|scope| {
            let masks = scope.spawn(|| textures(dir, folder, &HashSet::from([mask])));
            let bitmaps = textures(dir, folder, &HashSet::from([name]));
            (bitmaps, masks.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
        })
    };
    let texture = bitmaps?.remove(&name).context("vinyl bitmap is missing")?;
    let mask = masks?.remove(&mask).context("vinyl mask is missing")?;
    let _trace = blackbox_trace::scope("Vinyl: compose");
    compose(&texture, &mask, remap, colors, super::Paint::of(t, part).texture(LAYER))
}

/// Put `layer` over the body paint of `model`. It is drawn when the car is uploaded ([`CarModel::vinyl_skin`]).
pub(super) fn drape(model: &mut CarModel, layer: Arc<Texture>) -> Result<()> {
    ensure!(model.paint.is_some(), "a vinyl requires body paint");
    model.vinyl = Some(layer);
    Ok(())
}

/// The picture a car's paint surfaces show under a vinyl: RGBA8 texels, rows top to bottom.
pub struct VinylSkin {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl CarModel {
    /// Whether the body texture `t` is one of the paint surfaces the vinyl covers. The model's own texture of that name is
    /// the plain paint; all of them show the same [`vinyl_skin`](Self::vinyl_skin).
    pub fn wears_vinyl(&self, t: &Texture) -> bool {
        self.vinyl.is_some() && t.name.ends_with("_SKIN1") && t.name != "SPOILER_SKIN1"
    }

    /// The vinyl over the body paint; `None` without a vinyl. Its alpha is opaque, or with `coverage` the vinyl's own
    /// opacity, which the enhanced renderer reads to tell the vinyl from the paint around it.
    pub fn vinyl_skin(&self, coverage: bool) -> Option<VinylSkin> {
        let (layer, paint) = self.vinyl.as_ref().zip(self.paint.as_ref())?;
        let _trace = blackbox_trace::scope("Vinyl: paint skin");
        let rgba = compose::painted(layer, paint.rgb, coverage);
        Some(VinylSkin { width: layer.width, height: layer.height, rgba })
    }
}

#[cfg(test)]
mod bench_tests;
#[cfg(test)]
mod tests;

//! Prepared pictures in a cache folder: no game data.

use blackbox_modding::content::TextureConvert;
use blackbox_tpk::Texture;
use save_store::FileCache;
use sha2::{Digest, Sha256};

use super::*;
use crate::modding::content::replace::textures::picture;

struct Scratch(PathBuf);
impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("nfsmw-prepared-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A PNG with a gradient, hard edges and noise; its alpha varies too when `channels` is 4.
fn patterned(width: u32, height: u32, channels: usize) -> Vec<u8> {
    let mut noise = 12345u32;
    let mut data = Vec::new();
    for y in 0..height {
        for x in 0..width {
            noise = noise.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let edge = if (x / 5 + y / 3) % 2 == 0 { 200 } else { 20 };
            let pixel = [(x * 7) as u8, edge, (noise >> 16) as u8, (y * 9) as u8];
            data.extend_from_slice(&pixel[..channels]);
        }
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(if channels == 4 { png::ColorType::Rgba } else { png::ColorType::Rgb });
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&data).unwrap();
    writer.finish().unwrap();
    out
}

/// Every kind of texture a PNG becomes.
fn kinds() -> Vec<(Vec<u8>, TextureConvert, Option<u32>)> {
    vec![
        (patterned(64, 32, 3), TextureConvert::Auto, None),
        (patterned(64, 32, 4), TextureConvert::Auto, None),
        (patterned(64, 32, 4), TextureConvert::Bc1, Some(16)),
        (patterned(32, 32, 3), TextureConvert::Bc3, None),
        (patterned(30, 17, 4), TextureConvert::Auto, None),
        (patterned(16, 16, 3), TextureConvert::Rgba8, Some(8)),
    ]
}

fn made((bytes, convert, max_size): &(Vec<u8>, TextureConvert, Option<u32>)) -> Texture {
    picture("png", "T", bytes, *convert, *max_size).unwrap()
}

#[test]
fn every_kind_of_texture_comes_back_as_it_was_prepared() {
    let scratch = Scratch::new("same");
    let cache = FileCache::new(&scratch.0, LIMIT);
    for kind in kinds() {
        let texture = made(&kind);
        let key = key(PREPARATION, &kind.0, kind.1, kind.2);
        assert_eq!(load(&cache, &key, "T"), None);
        store(&cache, &key, &texture).unwrap();
        assert_eq!(load(&cache, &key, "T"), Some(texture));
    }
    assert_eq!(std::fs::read_dir(&scratch.0).unwrap().count(), kinds().len());
}

#[test]
fn the_file_the_options_and_the_preparation_each_make_another_entry() {
    let bytes = patterned(8, 8, 3);
    let mut other = bytes.clone();
    *other.last_mut().unwrap() ^= 1;
    let mut keys = vec![
        key(1, &bytes, TextureConvert::Auto, None),
        key(2, &bytes, TextureConvert::Auto, None),
        key(1, &other, TextureConvert::Auto, None),
        key(1, &bytes, TextureConvert::Bc1, None),
        key(1, &bytes, TextureConvert::Bc3, None),
        key(1, &bytes, TextureConvert::Rgba8, None),
        key(1, &bytes, TextureConvert::Auto, Some(0)),
        key(1, &bytes, TextureConvert::Auto, Some(8)),
    ];
    let all = keys.len();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), all);
}

#[test]
fn an_entry_that_does_not_describe_its_pixels_is_not_used() {
    let scratch = Scratch::new("odd");
    let cache = FileCache::new(&scratch.0, LIMIT);
    let key = [3; 32];
    let tail = |width: u32, mips: u32, format: u8| {
        let mut tail: Vec<u8> = [width, 4, mips].iter().flat_map(|number| number.to_le_bytes()).collect();
        tail.extend([format, 0]);
        tail
    };
    for (pixels, tail) in [(8, tail(8, 1, 0)), (8, tail(4, 2, 0)), (8, tail(4, u32::MAX, 0)), (8, tail(4, 1, 9))] {
        cache.put(&key, &[&vec![0; pixels], &tail]).unwrap();
        assert_eq!(load(&cache, &key, "T"), None, "{tail:?}");
    }
    cache.put(&key, &[b"short"]).unwrap();
    assert_eq!(load(&cache, &key, "T"), None);
    cache.put(&key, &[&[0; 8], &tail(4, 1, 0)]).unwrap();
    assert!(load(&cache, &key, "T").is_some());
}

/// When this fails, a picture is prepared differently than before and players' folders hold the old result: raise [`PREPARATION`] and
/// put the new hash here.
#[test]
fn the_preparation_is_the_one_the_entries_are_marked_with() {
    let mut hasher = Sha256::new();
    for kind in kinds() {
        let texture = made(&kind);
        hasher.update(format!("{:?} {:?}", texture.format, texture.alpha_usage));
        hasher.update([texture.width, texture.height, texture.mip_levels].map(u32::to_le_bytes).concat());
        hasher.update(&texture.data);
    }
    let hash: String = hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
    assert_eq!((PREPARATION, hash.as_str()), (1, "33a6625c964655521e3468412ea8de56110a74978668619e3b254f6b79b0d260"));
}

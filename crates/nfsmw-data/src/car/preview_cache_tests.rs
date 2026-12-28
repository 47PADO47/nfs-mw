use std::path::PathBuf;

use blackbox_tpk::{AlphaUsage, PixelFormat};

use super::*;

/// A scratch install holding `CARS/<folder>/VINYLS.BIN` with `bytes`.
fn install(name: &str, folder: &str, bytes: &[u8]) -> (PathBuf, GameDir) {
    let root = std::env::temp_dir().join(format!("nfsmw-data-preview-cache-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("CARS").join(folder)).unwrap();
    std::fs::write(root.join("CARS").join(folder).join("VINYLS.BIN"), bytes).unwrap();
    let dir = GameDir::open(&root).unwrap();
    (root, dir)
}

fn layer(fill: u8) -> Arc<Texture> {
    Arc::new(Texture {
        name: "__GARAGE_VINYL".into(),
        name_hash: 1,
        width: 1,
        height: 1,
        mip_levels: 1,
        format: PixelFormat::Argb8888,
        compression_type: 0,
        alpha_usage: AlphaUsage::None,
        alpha_sorting: false,
        alpha_blend: 0,
        flags: 0,
        tilable_uv: 0,
        data: vec![fill; 4],
        palette: Vec::new(),
    })
}

const COLORS: [[u8; 3]; 3] = [[1, 2, 3], [4, 5, 6], [7, 8, 9]];

#[test]
fn a_kept_layer_is_found_only_for_its_own_vinyl_colours_and_artwork() {
    let (root, dir) = install("key", "CAR", b"artwork");
    let cache = PreviewCache::default();
    let key = LayerKey::new(&dir, "CAR", 7, 2, COLORS);
    assert!(cache.layer(&key).is_none(), "a new cache keeps nothing");
    let kept = layer(9);
    cache.keep_layer(key.clone(), Arc::clone(&kept));
    let found = cache.layer(&LayerKey::new(&dir, "CAR", 7, 2, COLORS)).expect("the same vinyl finds its layer");
    assert!(Arc::ptr_eq(&found, &kept));
    // Another part, weighting, colour or car is another layer.
    assert!(cache.layer(&LayerKey::new(&dir, "CAR", 8, 2, COLORS)).is_none());
    assert!(cache.layer(&LayerKey::new(&dir, "CAR", 7, 1, COLORS)).is_none());
    assert!(cache.layer(&LayerKey::new(&dir, "CAR", 7, 2, [[1, 2, 3], [4, 5, 6], [7, 8, 10]])).is_none());
    assert!(cache.layer(&LayerKey::new(&dir, "OTHER", 7, 2, COLORS)).is_none());
    // A clone shares the cache.
    assert!(cache.clone().layer(&key).is_some());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_changed_artwork_file_misses_the_kept_layer() {
    let (root, dir) = install("file", "CAR", b"artwork");
    let cache = PreviewCache::default();
    let before = LayerKey::new(&dir, "CAR", 7, 0, COLORS);
    cache.keep_layer(before.clone(), layer(1));
    std::fs::write(root.join("CARS/CAR/VINYLS.BIN"), b"other artwork").unwrap();
    let after = LayerKey::new(&dir, "CAR", 7, 0, COLORS);
    assert_ne!(before, after, "the file's size is part of the key");
    assert!(cache.layer(&after).is_none(), "an edited VINYLS.BIN composes afresh");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_cache_keeps_one_layer_and_frees_it_with_the_last_clone() {
    let (root, dir) = install("bound", "CAR", b"artwork");
    let cache = PreviewCache::default();
    let first = layer(1);
    cache.keep_layer(LayerKey::new(&dir, "CAR", 1, 0, COLORS), Arc::clone(&first));
    cache.keep_layer(LayerKey::new(&dir, "CAR", 2, 0, COLORS), layer(2));
    assert!(cache.layer(&LayerKey::new(&dir, "CAR", 1, 0, COLORS)).is_none(), "a new layer replaces the old one");
    assert_eq!(Arc::strong_count(&first), 1, "the replaced layer is not held");
    let second = cache.layer(&LayerKey::new(&dir, "CAR", 2, 0, COLORS)).unwrap();
    let copy = cache.clone();
    drop(cache);
    assert_eq!(Arc::strong_count(&second), 2, "a clone still holds it");
    drop(copy);
    assert_eq!(Arc::strong_count(&second), 1, "dropping the session frees it");
    let _ = std::fs::remove_dir_all(root);
}

use blackbox_tpk::{PixelFormat, TextureSource, write_tpk};

use super::*;

#[test]
fn blacklist_rows_and_cards_use_their_own_mips_without_reopening_the_pack() {
    let root = std::env::temp_dir().join(format!("nfsmw-portrait-{}", std::process::id()));
    let pack = root.join(super::super::RIVALS_FILE);
    std::fs::create_dir_all(pack.parent().unwrap()).unwrap();
    let pixels = (0..5).flat_map(|level| std::iter::repeat_n(level as u8 + 1, (2048usize >> level).pow(2))).collect();
    let portrait = TextureSource::new("RIVAL_01", 2048, 2048, PixelFormat::Dxt5, 5, pixels);
    let flat = TextureSource::new("RIVAL_02", 512, 512, PixelFormat::Dxt5, 1, vec![7; 512 * 512]);
    std::fs::write(&pack, write_tpk("RIVALS", &[portrait, flat]).unwrap()).unwrap();
    let dir = GameDir::open(&root).unwrap();
    let mut assets = super::super::UiAssets::empty();
    (assets.textures, assets.parked) = super::super::load::rivals_and_tips(&dir);
    let hash = fe_hash_upper("RIVAL_01");
    let flat = fe_hash_upper("RIVAL_02");
    assert_eq!(assets.blacklist_portrait(flat, false), flat, "no small mip, use the original");
    assert_eq!(assets.parked.read(hash).unwrap().width, 2048, "the full portrait stays available");
    std::fs::remove_dir_all(root).unwrap();
    for (selected, side, byte) in [(false, 128, 5), (true, 1024, 2)] {
        let key = assets.blacklist_portrait(hash, selected);
        let texture = &assets.textures[&key];
        assert_eq!(texture.data.len(), side * side);
        assert!(texture.data.iter().all(|&b| b == byte));
        let image = assets.image(key).expect("no file is needed to show the list");
        assert_eq!((image.width, image.height), (side as u32, side as u32));
    }
}

#[test]
fn a_big_picture_leaves_its_pixels_in_the_file_and_a_small_one_keeps_them() {
    let picture = |name: &str, side: u32| {
        TextureSource::new(name, side, side, PixelFormat::Dxt1, 1, vec![side as u8; (side * side / 2) as usize])
    };
    let root = std::env::temp_dir().join(format!("nfsmw-parked-{}", std::process::id()));
    std::fs::create_dir_all(root.join("GLOBAL")).unwrap();
    std::fs::write(root.join("GLOBAL/P.BIN"), write_tpk("P", &[picture("BIG", 1024), picture("SMALL", 64)]).unwrap())
        .unwrap();
    let dir = GameDir::open(&root).unwrap();
    let all = read_wanted(&dir, "GLOBAL/P.BIN", |_| true).unwrap();
    let mut textures: Textures = all.iter().map(|texture| (texture.name_hash, texture.clone())).collect();
    let mut parked = Parked::new(&dir);
    parked.park("GLOBAL/P.BIN", &mut textures);
    let [big, small] = &all[..] else { panic!("two pictures") };
    assert!(textures[&big.name_hash].data.is_empty() && textures[&big.name_hash].width == 1024);
    assert_eq!(parked.read(big.name_hash).as_ref(), Some(big));
    assert_eq!(&textures[&small.name_hash], small);
    assert!(parked.read(small.name_hash).is_none());
    std::fs::remove_dir_all(root).unwrap();
}

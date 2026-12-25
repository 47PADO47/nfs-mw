use blackbox_tpk::{PixelFormat, TextureSource, write_tpk};

use super::*;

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

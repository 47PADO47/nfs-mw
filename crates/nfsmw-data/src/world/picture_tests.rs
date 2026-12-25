use blackbox_tpk::{
    PackForm, PixelFormat, TextureSource, WriteOptions, full_mip_count, mip_level_size, write_tpk, write_tpk_with,
};

use super::*;

/// A BC1 picture of `side` by `side` whose levels each hold their own number.
fn source(name: &str, side: u32) -> TextureSource {
    let levels = full_mip_count(side, side);
    let level = |level| vec![level as u8 + 1; mip_level_size(PixelFormat::Dxt1, side, side, level)];
    TextureSource::new(name, side, side, PixelFormat::Dxt1, levels, (0..levels).flat_map(level).collect())
}

fn temporary(name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("nfsmw-picture-{name}-{}", std::process::id()));
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn a_picture_leaves_its_finest_levels_in_its_file_and_gets_them_back() {
    let texture = source("WALL", 1024).into_texture();
    let mut bytes = vec![0xEE; 128];
    bytes.extend_from_slice(&texture.data);
    let path = temporary("dds", &bytes);
    let picture = Picture::coarse(texture.clone(), Some(&path), &bytes);
    assert_eq!(picture.texture.width, 512);
    assert_eq!(*picture.whole().unwrap(), texture);
    std::fs::remove_file(path).unwrap();
    assert!(picture.whole().is_err(), "it was read from the file");
    let kept = Picture::coarse(texture.clone(), None, &bytes);
    assert_eq!(*kept.whole().unwrap(), texture, "without a file it is kept in memory");
    let small = Picture::coarse(source("SMALL", 64).into_texture(), None, &[]);
    assert!(small.finer.is_none());
}

#[test]
fn a_renamed_picture_is_streamed_by_its_new_name() {
    let picture = Picture::coarse(source("WALL", 1024).into_texture(), None, &[]);
    let renamed = picture.renamed(|texture| texture.name_hash = 5);
    assert_eq!((renamed.texture.name_hash, renamed.finer.unwrap().name_hash), (5, 5));
}

#[test]
fn a_pack_file_is_read_without_the_finest_levels_of_the_textures_that_may() {
    let plain = WriteOptions { form: PackForm::Plain, ..Default::default() };
    let textures = [source("WALL", 1024), source("KEEP", 1024), source("SMALL", 64)];
    let pack = write_tpk_with("P", &textures, &plain).unwrap();
    let path = temporary("pack", &pack);
    let pictures = read_pictures(&path, &|name| name != "KEEP").unwrap().expect("a plain pack");
    let find = |name: &str| pictures.iter().find(|picture| picture.texture.name == name).unwrap();
    assert_eq!((find("WALL").texture.width, find("KEEP").texture.width), (512, 1024));
    assert_eq!(find("WALL").whole().unwrap().data, source("WALL", 1024).into_texture().data);
    assert!(find("SMALL").finer.is_none());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn a_pack_of_compressed_textures_must_be_read_whole() {
    let path = temporary("streamed", &write_tpk("P", &[source("WALL", 1024)]).unwrap());
    assert!(read_pictures(&path, &|_| true).unwrap().is_none());
    std::fs::remove_file(path).unwrap();
}

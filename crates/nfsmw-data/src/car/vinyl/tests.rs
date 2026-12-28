use std::path::PathBuf;

use blackbox_tpk::{PackForm, PixelFormat, TextureSource, WriteOptions, mip_level_size, write_tpk_with};

use super::*;

/// A texture source of `format` named `name`, its pixels filled with `fill`.
fn source(name: &str, format: PixelFormat, size: u32, fill: u8) -> TextureSource {
    TextureSource::new(name, size, size, format, 1, vec![fill; mip_level_size(format, size, size, 0)])
}

fn pack(form: PackForm, textures: &[TextureSource]) -> Vec<u8> {
    write_tpk_with("VINYLS", textures, &WriteOptions { form, filename: None }).unwrap()
}

/// A scratch install with a car folder holding `files`.
fn install(name: &str, files: &[(&str, Vec<u8>)]) -> (PathBuf, GameDir) {
    let root = std::env::temp_dir().join(format!("nfsmw-data-vinyl-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("CARS/CAR")).unwrap();
    for (file, bytes) in files {
        std::fs::write(root.join("CARS/CAR").join(file), bytes).unwrap();
    }
    let dir = GameDir::open(&root).unwrap();
    (root, dir)
}

#[test]
fn the_artwork_read_takes_only_the_wanted_textures_and_prefers_vinyls_bin() {
    for form in [PackForm::Streamed, PackForm::Plain] {
        let vinyls = pack(
            form,
            &[
                source("CAR_VINYL_A", PixelFormat::Dxt5, 64, 1),
                source("CAR_VINYL_A_MASK", PixelFormat::Dxt1, 64, 2),
                source("CAR_VINYL_B", PixelFormat::Dxt5, 64, 3),
                source("CAR_VINYL_B_MASK", PixelFormat::Dxt1, 64, 4),
            ],
        );
        let previnyl = pack(
            form,
            &[source("CAR_VINYL_A", PixelFormat::Dxt5, 32, 5), source("CAR_PRESET", PixelFormat::Dxt5, 32, 6)],
        );
        let (root, dir) = install(&format!("{form:?}"), &[("VINYLS.BIN", vinyls.clone()), ("PREVINYL.BIN", previnyl)]);
        let wanted: HashSet<u32> = ["CAR_VINYL_A", "CAR_VINYL_A_MASK", "CAR_PRESET"].map(bstring_hash).into();
        let found = textures(&dir, "CAR", &wanted).unwrap();
        assert_eq!(found.keys().copied().collect::<HashSet<_>>(), wanted, "{form:?}");
        assert_eq!(found[&bstring_hash("CAR_VINYL_A")].width, 64, "VINYLS.BIN goes first");
        assert_eq!(found[&bstring_hash("CAR_PRESET")].data[0], 6);
        // The textures are those the whole-file read finds.
        let whole = blackbox_tpk::read_texture_packs_filtered(&vinyls, |h| wanted.contains(&h)).unwrap();
        for texture in whole.into_iter().flat_map(|pack| pack.textures) {
            assert_eq!(found[&texture.name_hash], texture, "{form:?} {}", texture.name);
        }
        let _ = std::fs::remove_dir_all(root);
    }
}

/// Makes the lazy `VINYLS.BIN` of a converted car.
struct Converted(Vec<u8>);

impl game_install::LazySource for Converted {
    fn read(&self, _key: &str) -> std::io::Result<Vec<u8>> {
        Ok(self.0.clone())
    }
}

#[test]
fn the_artwork_of_a_lazy_file_comes_from_its_source() {
    let vinyls = pack(PackForm::Streamed, &[source("CAR_VINYL_A", PixelFormat::Dxt5, 64, 1)]);
    let (root, dir) = install("lazy", &[("VINYLS.BIN", game_install::lazy_stub("test.cars", "vinyls"))]);
    dir.add_lazy_source("test.cars", std::sync::Arc::new(Converted(vinyls)));
    let name = bstring_hash("CAR_VINYL_A");
    let found = textures(&dir, "CAR", &HashSet::from([name])).unwrap();
    assert_eq!(found[&name].width, 64);
    let _ = std::fs::remove_dir_all(root);
}

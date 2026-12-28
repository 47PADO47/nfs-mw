use blackbox_tpk::{AlphaUsage, PackForm, TextureSource, WriteOptions, write_tpk_with};

use super::*;

/// A DXT1 texture with a full mip chain whose bytes say where they are.
fn texture(name: &str, width: u32, height: u32) -> Texture {
    let mip_levels = blackbox_tpk::full_mip_count(width, height);
    let len: usize = (0..mip_levels).map(|l| blackbox_tpk::mip_level_size(PixelFormat::Dxt1, width, height, l)).sum();
    Texture {
        name: name.into(),
        name_hash: blackbox_hash::bstring_hash(name),
        width,
        height,
        mip_levels,
        format: PixelFormat::Dxt1,
        compression_type: 0x22,
        alpha_usage: AlphaUsage::None,
        alpha_sorting: false,
        alpha_blend: 0,
        flags: 0,
        tilable_uv: 3,
        data: (0..len).map(|i| (i / 8 * 31 + i) as u8).collect(),
        palette: Vec::new(),
    }
}

#[test]
fn a_big_texture_gives_up_levels_until_it_is_small_and_a_small_one_none() {
    let skipped_of = |texture: &Texture| {
        cut(texture, Source::Memory(Arc::new(texture.clone()), 0)).map_or(0, |(_, finer)| finer.levels)
    };
    assert_eq!(skipped_of(&texture("A", 256, 256)), 0);
    assert_eq!(skipped_of(&texture("A", 1024, 512)), 1, "349 KiB, then 87");
    assert_eq!(skipped_of(&texture("A", 1024, 8192)), 2, "never more than two");
    let mut odd = texture("A", 1024, 1024);
    odd.format = PixelFormat::Argb8888;
    assert_eq!(skipped_of(&odd), 0, "only what is drawn compressed");
}

#[test]
fn a_coarse_texture_and_its_finer_levels_make_the_whole() {
    let whole = Arc::new(texture("A", 1024, 2048));
    let (coarse, finer) = cut(&whole, Source::Memory(whole.clone(), 0)).expect("it is big");
    assert_eq!((coarse.width, coarse.height, coarse.mip_levels), (256, 512, whole.mip_levels - 2));
    assert_eq!(coarse.mip(0), whole.mip(2));
    let read = finer.read().unwrap();
    assert_eq!([read, coarse.data.clone()].concat(), whole.data);
    assert_eq!(finer.level(1), ([512, 1024], whole.mip(1).unwrap().len()));
}

/// A stream file with one shared set at 0x800: a pack, a chunk of another kind and a second pack.
fn stream(packs: [&[Texture]; 2]) -> (Vec<u8>, StreamingSection) {
    let mut file = vec![0xEE; 0x800];
    for (n, textures) in packs.iter().enumerate() {
        let sources: Vec<TextureSource> = textures.iter().map(TextureSource::from).collect();
        let options = WriteOptions { form: PackForm::Plain, ..Default::default() };
        let pack = write_tpk_with(&format!("PACK{n}"), &sources, &options).unwrap();
        file.extend_from_slice(&pack);
        file.extend_from_slice(&0x0003_4159u32.to_le_bytes());
        file.extend_from_slice(&120u32.to_le_bytes());
        file.resize(file.len() + 120, 7);
    }
    let section = StreamingSection {
        name: "Y0".into(),
        number: 2500,
        file_type: 0,
        file_offset: 0x800,
        size: (file.len() - 0x800) as u32,
        compressed_size: 0,
        perm_size: 0,
        priority: 0,
        center: [0.0, 0.0],
        radius: 0.0,
        checksum: 0,
    };
    (file, section)
}

#[test]
fn a_section_read_coarse_is_the_whole_one_with_the_finest_levels_left_in_the_file() {
    let textures = [texture("BIG", 2048, 2048), texture("SMALL", 64, 64), texture("KEPT", 1024, 1024)];
    let (bytes, section) = stream([&textures[..2], &textures[2..]]);
    let path = std::env::temp_dir().join(format!("nfsmw-coarse-{}.bun", std::process::id()));
    std::fs::write(&path, &bytes).unwrap();
    let shared: Arc<Path> = path.as_path().into();
    let mut file = File::open(&path).unwrap();
    let coarse = load(&mut file, &shared, 3, &section, &|name, _| name != "KEPT").unwrap().expect("plain packs");
    let whole = super::super::load_section(&mut file, 3, &section).unwrap();
    let big = |data: &SectionData| data.textures.iter().position(|t| t.name == "BIG").expect("it is there");
    let (mut others, at) = (coarse.textures.clone(), big(&whole));
    assert_eq!(big(&coarse), at);
    others[at] = whole.textures[at].clone();
    assert_eq!(others, whole.textures);
    let [finer] = &coarse.finer[..] else { panic!("one texture was left coarse") };
    assert_eq!(finer.name_hash, textures[0].name_hash);
    assert_eq!([finer.read().unwrap(), coarse.textures[at].data.clone()].concat(), whole.textures[at].data);
    let cut = finer.clone().without_finest(1).expect("one level remains");
    assert_eq!((cut.width, cut.levels), (1024, 1));
    assert_eq!(cut.read().unwrap(), whole.textures[at].mip(1).unwrap());
    assert!(finer.clone().without_finest(2).is_none());
    drop(file);
    std::fs::remove_file(&path).unwrap();
}

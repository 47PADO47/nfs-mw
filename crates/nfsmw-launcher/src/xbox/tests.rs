use super::*;

#[test]
#[ignore = "requires an owned USA image, a PC install and a fresh output directory"]
fn xbox_owned_disc() -> Result<()> {
    use std::{env, path::PathBuf, time::Instant};
    let iso = PathBuf::from(env::var_os("NFSMW_XBOX_ISO").context("ISO")?);
    let pc = PathBuf::from(env::var_os("NFSMW_GAME_DIR").context("PC")?);
    let mods = PathBuf::from(env::var_os("NFSMW_XBOX_TEST_OUTPUT").context("Output")?);
    fs::create_dir(&mods)?;
    let stop = Progress::default();
    std::thread::scope(|scope| -> Result<()> {
        let task = scope.spawn(|| install(&iso, &pc, &mods, Part::Vinyls, &stop));
        while !task.is_finished() && stop.part().unwrap_or_default() < 0.03 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        stop.stop();
        let error = task.join().expect("conversion thread").unwrap_err();
        assert!(format!("{error:#}").contains("cancelled"));
        assert_eq!(fs::read_dir(&mods)?.count(), 0);
        Ok(())
    })?;
    for part in [Part::World, Part::Vinyls] {
        let now = Instant::now();
        let progress = Progress::default();
        install(&iso, &pc, &mods, part, &progress)?;
        assert_eq!(progress.part(), Some(1.0));
        println!("{part:?} installed in {:?}", now.elapsed());
    }
    let mut count = 0;
    for (car, _) in usa::CARS {
        let path = mods.join(Part::Vinyls.id()).join("files/CARS").join(car).join("VINYLS.BIN");
        blackbox_tpk::visit_textures_ranged(
            &mut fs::File::open(path)?,
            |_| true,
            |texture| {
                assert_eq!((texture.width, texture.height, texture.data.len()), (1024, 1024, 4 * 1024 * 1024));
                count += 1;
            },
        )?;
    }
    assert_eq!(count, VINYLS);
    let sky = fs::read(mods.join(Part::World.id()).join("files").join(SKY_FILE))?;
    let packs = blackbox_tpk::read_texture_packs_filtered(&sky, |key| usa::SKY.contains(&key))?;
    assert_eq!(packs[0].textures.len(), 8);
    for texture in &packs[0].textures {
        assert!(matches!((texture.width, texture.height, texture.mip_levels), (256, 256, 5) | (1024, 512, 1)));
        assert!(texture.mip(texture.mip_levels - 1).is_some());
    }
    Ok(())
}

#[test]
fn xbox_wrong_disc_creates_no_mod_or_staging_folder() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let image = temp.path().join("wrong.iso");
    fs::write(&image, b"Not a game")?;
    let mods = temp.path().join("mods");
    let error = install(&image, temp.path(), &mods, Part::World, &Progress::default()).unwrap_err();
    assert!(error.to_string().contains("USA"));
    assert!(!mods.exists());
    Ok(())
}

#[test]
fn xbox_stopping_or_failing_after_writing_leaves_the_previous_mod_alone() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mods = temp.path().join("mods");
    let part = Part::Vinyls;
    stage_mod(&mods, part, &Progress::default(), |stage| Ok(fs::write(stage.join("before"), "ok")?))?;
    let progress = Progress::default();
    let result = stage_mod(&mods, part, &progress, |stage| {
        fs::write(stage.join("partial"), "partial")?;
        progress.stop();
        Ok(())
    });
    assert!(result.unwrap_err().to_string().contains("cancelled"));
    assert!(stage_mod(&mods, part, &Progress::default(), |_| anyhow::bail!("disk full")).is_err());
    assert_eq!(fs::read_to_string(mods.join(part.id()).join("before"))?, "ok");
    assert_eq!(fs::read_dir(temp.path())?.count(), 1);
    assert_eq!(fs::read_dir(mods)?.count(), 1);
    Ok(())
}

#[test]
fn xbox_world_respects_the_priority_of_a_native_texture_pack() -> Result<()> {
    use blackbox_tpk::{PixelFormat, read_dds};
    use nfsmw_data::texture_packs::{ModFolder, SourceSpec, TexturePacks};
    let temp = tempfile::tempdir()?;
    let mods = temp.path().join("mods");
    let part = Part::World;
    let bytes = pixels::dds(&[0xAA; 8192], 128, 128, PixelFormat::Dxt1)?;
    stage_mod(&mods, part, &Progress::default(), |stage| {
        fs::create_dir(stage.join("textures"))?;
        Ok(fs::write(stage.join("textures/0x12345678.dds"), &bytes)?)
    })?;
    let dir = mods.join(part.id());
    let manifest = versions::read(&dir)?;
    assert!(dir.join(".nfsmw-local-only").is_file());
    assert_eq!(manifest.license.as_deref(), Some("LicenseRef-Local-Disc-Only"));
    let source = SourceSpec { id: manifest.id, root: dir.join("textures"), priority: manifest.priority };
    let personal = mods.join("personal");
    let packs = TexturePacks::new(vec![source], vec![ModFolder { dir: personal.clone(), priority: 100 }], 0);
    let mut image = read_dds("test", &bytes)?;
    assert_eq!(image.mip_levels, 8);
    assert_eq!(image.mip(7).unwrap().len(), 8);
    image.name_hash = 0x1234_5678;
    image.data.fill(0);
    let floor = packs.floor(&personal.join("files/TRACKS/STREAML2RA.BUN"));
    assert_eq!(packs.apply_above(floor, std::slice::from_mut(&mut image)), 0);
    assert_eq!(image.data[0], 0);
    assert_eq!(packs.apply_above(None, std::slice::from_mut(&mut image)), 1);
    assert_eq!(image.data[0], 0xAA);
    Ok(())
}

#[test]
fn xbox_world_table_has_distinct_targets_and_bounded_dimensions() {
    let mut seen = std::collections::HashSet::new();
    for section in usa::WORLD {
        for &(key, _, w, h, _) in section.images {
            assert!(seen.insert(key));
            assert!(w.is_power_of_two() && h.is_power_of_two() && w.max(h) <= 4096);
        }
    }
    assert_eq!(seen.len(), 72);
    assert!(usa::SKY.iter().all(|key| seen.insert(*key)));
}

#[test]
#[ignore = "requires an owned USA image, a PC install and a fresh output directory"]
fn xbox_owned_movies() -> Result<()> {
    use nfsmw_data::xbox_movies::FILMS;
    use std::{env, path::PathBuf, time::Instant};
    let iso = PathBuf::from(env::var_os("NFSMW_XBOX_ISO").context("ISO")?);
    let pc = PathBuf::from(env::var_os("NFSMW_GAME_DIR").context("PC")?);
    let mods = PathBuf::from(env::var_os("NFSMW_XBOX_TEST_OUTPUT").context("Output")?);
    fs::create_dir(&mods)?;
    let now = Instant::now();
    let progress = Progress::default();
    install(&iso, &pc, &mods, Part::Movies, &progress)?;
    assert_eq!(progress.part(), Some(1.));
    let dir = mods.join(Part::Movies.id());
    let movies = dir.join("files/XBOX_MOVIES");
    assert_eq!(fs::read_dir(&movies)?.count(), FILMS.len());
    assert!(dir.join(".nfsmw-local-only").is_file());
    for film in FILMS {
        assert_eq!(movies.join(film.file()).metadata()?.len(), film.bytes);
    }
    println!("{} movies imported in {:?}", FILMS.len(), now.elapsed());
    Ok(())
}

#[test]
fn xbox_movie_pack_is_private_and_contains_only_the_matched_english_clips() -> Result<()> {
    use nfsmw_data::xbox_movies::{FILMS, MOD_ID};
    let temp = tempfile::tempdir()?;
    let mods = temp.path().join("mods");
    stage_mod(&mods, Part::Movies, &Progress::default(), |_| Ok(()))?;
    let manifest = versions::read(&mods.join(MOD_ID))?;
    assert_eq!(manifest.license.as_deref(), Some("LicenseRef-Local-Disc-Only"));
    assert!(manifest.priority < 0);
    let mut names = std::collections::BTreeSet::new();
    for film in FILMS {
        assert!(names.insert(film.file()));
        assert!(film.file().ends_with("_english_ntsc.wmv"));
        assert_eq!(Path::new(&film.file()).components().count(), 1);
        assert!(film.sha256.len() == 64 && film.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(film.size[0] * 9, film.size[1] * 16);
    }
    assert_eq!(names.len(), 32);
    assert!(!names.contains("eahd_bumper_english_ntsc.wmv"));
    assert_eq!(FILMS.iter().filter(|f| f.size == [1280, 720]).count(), 27);
    Ok(())
}

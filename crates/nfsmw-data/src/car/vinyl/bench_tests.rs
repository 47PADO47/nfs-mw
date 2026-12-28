//! Installed-game checks of the garage's vinyl rebuilds: how long a preview step takes on a car with big vinyls, and that
//! the banded, cached rebuild draws what the single-pass whole-file rebuild drew. Point `NFSMW_TEST_OVERLAY` at a mod's
//! `files` folder that replaces a car's `VINYLS.BIN` (4K artwork is the slow case) and `NFSMW_TEST_CAR` at that car.
use std::time::Instant;

use blackbox_hash::bstring_hash;
use game_install::GameDir;

use super::super::customization::{Catalog, Category, Inventory, Selection};
use super::super::{CarModel, CarTables, LoadOptions, PreviewCache, load_customized, load_customized_driving};
use super::compose::tests::reference_compose;
use super::names;

fn installed() -> Option<(GameDir, String)> {
    let mut dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR")?).ok()?;
    if let Some(path) = std::env::var_os("NFSMW_TEST_OVERLAY") {
        dir.add_overlay("test", path, 1).unwrap();
    }
    Some((dir, std::env::var("NFSMW_TEST_CAR").unwrap_or_else(|_| "GTI".into())))
}

fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

const OPTIONS: LoadOptions = LoadOptions { lod: 'A', all_parts: false, preset: None };

/// The car's offered vinyl parts, the biggest artwork first, read the way the rebuild read it before (the whole file).
fn biggest_vinyls(dir: &GameDir, car: &str, catalog: &Catalog) -> Vec<(u32, u32)> {
    let tables = CarTables::load(dir).unwrap();
    let car_type = tables.car_type_for_folder(car).unwrap().clone();
    let named: Vec<_> = catalog.choices[Category::Vinyl as usize]
        .iter()
        .map(|choice| {
            let part = tables.parts.by_name_hash(choice.hash).unwrap();
            (choice.hash, bstring_hash(&names(&tables, &car_type, part).0))
        })
        .collect();
    let bytes = crate::read_unwrapped(dir, &format!("CARS/{car}/VINYLS.BIN")).unwrap();
    let packs =
        blackbox_tpk::read_texture_packs_filtered(&bytes, |h| named.iter().any(|(_, name)| *name == h)).unwrap();
    let widths: std::collections::HashMap<u32, u32> =
        packs.iter().flat_map(|pack| &pack.textures).map(|t| (t.name_hash, t.width)).collect();
    let mut vinyls: Vec<_> = named.iter().map(|(part, name)| (*part, widths.get(name).copied().unwrap_or(0))).collect();
    vinyls.sort_by_key(|(_, width)| std::cmp::Reverse(*width));
    vinyls
}

/// Times the garage preview steps of one car: the catalog, then vinyl and part changes, each loaded as the driven car and
/// as the shop's showroom car, without and with a session cache. Prints the times; asserts nothing about them.
#[test]
#[ignore = "requires an installed game (NFSMW_GAME_DIR, optional NFSMW_TEST_OVERLAY and NFSMW_TEST_CAR)"]
fn installed_garage_preview_timing() {
    let Some((dir, car)) = installed() else { return };
    let inventory = Inventory::load(&dir).unwrap();
    for round in 0..2 {
        let start = Instant::now();
        let catalog = inventory.catalog(&dir, &car).unwrap();
        println!("catalog {round}: {:.1} ms, {} vinyls", ms(start), catalog.choices[Category::Vinyl as usize].len());
    }
    let catalog = inventory.catalog(&dir, &car).unwrap();
    let vinyls = biggest_vinyls(&dir, &car, &catalog);
    println!("biggest vinyls: {:?}", vinyls.iter().take(4).map(|(_, width)| width).collect::<Vec<_>>());
    let spoilers = &catalog.choices[Category::Spoiler as usize];
    for cache in [None, Some(PreviewCache::default())] {
        let mut selection = Selection::default();
        let mut steps = Vec::new();
        blackbox_trace::global().start(blackbox_trace::MAX_EVENTS);
        // The biggest vinyl, then part changes under it, then a smaller vinyl and part changes under that.
        for step in 0..6 {
            match step {
                0 | 3 => selection.parts[Category::Vinyl as usize] = vinyls.get(step / 3).map(|(part, _)| *part),
                _ => selection.parts[Category::Spoiler as usize] = spoilers.get(step).map(|p| p.hash),
            }
            let start = Instant::now();
            let driving = match &cache {
                Some(cache) => cache.load_driving(&dir, &car, &OPTIONS, &selection),
                None => load_customized_driving(&dir, &car, &OPTIONS, &selection),
            };
            let driving_ms = ms(start);
            let start = Instant::now();
            let shown = match &cache {
                Some(cache) => cache.load(&dir, &car, &OPTIONS, &selection),
                None => load_customized(&dir, &car, &OPTIONS, &selection),
            };
            let shown_ms = ms(start);
            let driving = driving.unwrap();
            let layer = driving.vinyl.as_ref().map(|t| t.width);
            // The renderer uploads the painted skin.
            if step == 0 {
                let start = Instant::now();
                let skin = driving.vinyl_skin(false);
                println!("painting the {:?} px skin: {:.1} ms", skin.map(|skin| skin.width), ms(start));
            }
            drop(shown.unwrap());
            println!("step {step}: driving {driving_ms:.1} ms, showroom {shown_ms:.1} ms, vinyl width {layer:?}");
            steps.push(driving_ms + shown_ms);
        }
        let capture = blackbox_trace::global().stop().unwrap();
        for (name, total) in capture.totals() {
            println!("  {name}: {} calls, {:.1} ms", total.count, total.total_us / 1000.0);
        }
        let mean = steps.iter().sum::<f64>() / steps.len() as f64;
        println!(
            "{}: mean step (driving + showroom) {mean:.1} ms",
            if cache.is_some() { "cached" } else { "uncached" }
        );
    }
}

/// Every texture of `a` equals the same texture of `b`.
fn same_textures(a: &CarModel, b: &CarModel, what: &str) {
    assert_eq!(a.textures.len(), b.textures.len(), "{what}");
    for (hash, texture) in &a.textures {
        assert!(b.textures.get(hash) == Some(texture), "{what}: {} differs", texture.name);
    }
    assert!(a.vinyl == b.vinyl, "{what}: the vinyl differs");
}

/// The rebuild through a session cache, hit or missed, equals the rebuild without one; and the vinyl layer of the biggest
/// vinyls equals the single-pass composition of the artwork read from the whole file.
#[test]
#[ignore = "requires an installed game (NFSMW_GAME_DIR, optional NFSMW_TEST_OVERLAY and NFSMW_TEST_CAR)"]
fn installed_cached_vinyl_rebuilds_equal_the_uncached_ones() {
    let Some((dir, car)) = installed() else { return };
    let inventory = Inventory::load(&dir).unwrap();
    let catalog = inventory.catalog(&dir, &car).unwrap();
    let tables = CarTables::load(&dir).unwrap();
    let car_type = tables.car_type_for_folder(&car).unwrap().clone();
    let bytes = crate::read_unwrapped(&dir, &format!("CARS/{car}/VINYLS.BIN")).unwrap();
    let cache = PreviewCache::default();
    let mut selection = Selection::default();
    for (part, width) in biggest_vinyls(&dir, &car, &catalog).into_iter().take(3) {
        selection.parts[Category::Vinyl as usize] = Some(part);
        selection.vinyl_colors = [Some([240, 30, 10]), Some([30, 230, 60]), None];
        let plain = load_customized_driving(&dir, &car, &OPTIONS, &selection).unwrap();
        let missed = cache.load_driving(&dir, &car, &OPTIONS, &selection).unwrap();
        let hit = cache.load_driving(&dir, &car, &OPTIONS, &selection).unwrap();
        same_textures(&plain, &missed, "a cache miss");
        same_textures(&plain, &hit, "a cache hit");
        selection.parts[Category::Spoiler as usize] =
            catalog.choices[Category::Spoiler as usize].first().map(|p| p.hash);
        let reused = cache.load(&dir, &car, &OPTIONS, &selection).unwrap();
        same_textures(&load_customized(&dir, &car, &OPTIONS, &selection).unwrap(), &reused, "another part");
        // The layer against the single-pass composition of the whole file's artwork.
        let vinyl = tables.parts.by_name_hash(part).unwrap();
        let (name, mask) = names(&tables, &car_type, vinyl);
        let wanted = [bstring_hash(&name), bstring_hash(&mask)];
        let packs = blackbox_tpk::read_texture_packs_filtered(&bytes, |h| wanted.contains(&h)).unwrap();
        let found: Vec<_> = packs.into_iter().flat_map(|pack| pack.textures).collect();
        let pick = |hash| found.iter().find(|t| t.name_hash == hash).unwrap();
        let remap = tables.parts.attribute(vinyl, "NUMREMAPCOLOURS").unwrap_or(0) as usize;
        let colors = std::array::from_fn(|i| {
            selection.vinyl_colors[i].unwrap_or_else(|| {
                let slots = super::super::customization::resolve(&tables, &car_type, &selection).unwrap();
                slots[79 + i].map(|p| super::super::Paint::of(&tables, &p).rgb).unwrap_or([255; 3])
            })
        });
        let reference = reference_compose(pick(wanted[0]), pick(wanted[1]), remap, colors);
        assert_eq!(hit.vinyl.as_ref().unwrap().data, reference, "{name} ({width} px)");
        println!("{name}: {width} px, remap {remap}: equal");
        selection.parts[Category::Spoiler as usize] = None;
    }
}

/// The look through the artwork, a picture at a time on several threads, offers what reading all of it at once offers.
#[test]
#[ignore = "requires an installed game (NFSMW_GAME_DIR, optional NFSMW_TEST_OVERLAY and NFSMW_TEST_CAR)"]
fn installed_offered_vinyls_are_the_ones_with_matching_artwork() {
    let Some((dir, car)) = installed() else { return };
    let tables = CarTables::load(&dir).unwrap();
    let car_type = tables.car_type_for_folder(&car).unwrap().clone();
    let parts: Vec<_> = tables.parts.parts().iter().filter(|part| part.part_id == 79).collect();
    let hashes = |part: &blackbox_carparts::Part| {
        let (artwork, mask) = names(&tables, &car_type, part);
        (bstring_hash(&artwork), bstring_hash(&mask))
    };
    let wanted = parts.iter().flat_map(|part| <[u32; 2]>::from(hashes(part))).collect();
    let all = super::textures(&dir, &car, &wanted).unwrap();
    let start = Instant::now();
    let offered = super::available(&dir, &car, &tables, &car_type).unwrap();
    println!("{} vinyls of {car} in {:.1} ms", offered.len(), ms(start));
    for part in parts {
        let (artwork, mask) = hashes(part);
        let pair = all.get(&artwork).zip(all.get(&mask));
        let usable = pair.is_some_and(|(a, b)| {
            (a.width, a.height) == (b.width, b.height) && super::compose::decodable(a) && super::compose::decodable(b)
        });
        let colours = tables.parts.attribute(part, "NUMREMAPCOLOURS").unwrap_or(0) <= 3;
        assert_eq!(offered.contains(&part.name_hash), usable && colours, "{}", tables.parts.name(part));
    }
}

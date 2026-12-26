use blackbox_collision::CollisionWorld;
use game_install::GameDir;
use nfsmw_data::world::{DEFAULT_TRACK, WorldIndex};

use super::Zones;

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_start_has_local_collision_while_unrelated_tiles_can_load() {
    let Some(path) = std::env::var_os("NFSMW_GAME_DIR") else { return };
    let dir = GameDir::open(path).unwrap();
    let index = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    let mut zones = Zones::new(index.visible.clone(), &index.sections);
    zones.update(333.0, 2517.0);
    let wanted = zones.wanted();
    let mut collision = CollisionWorld::new(index.collision_grid);
    for &i in &wanted {
        let tile = &index.sections[i];
        let bytes = dir.read_range(&index.stream_file, u64::from(tile.file_offset), tile.size as usize).unwrap();
        let packs = blackbox_collision::read_collision_packs(&bytes).unwrap();
        for pack in packs {
            collision.insert(pack);
        }
    }
    let point = super::super::space::to_physics(glam::Vec3::new(333.0, 2517.0, 0.0));
    assert_eq!(zones.name().as_deref(), Some("A1"));
    assert!(!index.sections.iter().any(|s| s.number == 101), "zone names are not resident tile identities");
    assert_eq!(collision.resident_near(point, 20.0), Some(true));
    assert!(collision.remove(118).is_some());
    assert_eq!(collision.resident_near(point, 20.0), Some(true), "distant loading cannot freeze the car");
    assert!(collision.remove(101).is_some());
    assert_eq!(collision.resident_near(point, 20.0), Some(false), "missing local road must pause simulation");
}

/// A 64 m cell of the grid names sections the zone never loads in about one place in a hundred. The car does not wait
/// for those, so the ground under it must come from what the zone does load.
#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_zones_load_the_ground_under_every_place_that_names_a_section_they_do_not_load() {
    let Some(path) = std::env::var_os("NFSMW_GAME_DIR") else { return };
    let dir = GameDir::open(path).unwrap();
    let index = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    let zones = Zones::new(index.visible.clone(), &index.sections);
    let packs: Vec<_> = (index.sections.iter())
        .map(|tile| {
            let bytes = dir.read_range(&index.stream_file, u64::from(tile.file_offset), tile.size as usize).unwrap();
            blackbox_collision::read_collision_packs(&bytes).unwrap()
        })
        .collect();
    let world = |tiles: &mut dyn Iterator<Item = usize>| {
        let mut world = CollisionWorld::new(index.collision_grid.clone());
        tiles.flat_map(|i| packs[i].iter().cloned()).for_each(|pack| world.insert(pack));
        world
    };
    let whole = world(&mut (0..packs.len()));
    let (mut named, mut bare) = (0, Vec::new());
    for boundary in index.visible.boundaries.iter().filter(|b| zones.inside(b.centre) == Some(b.section)) {
        let zone = world(&mut zones.wanted_from(std::iter::once(boundary.section)).into_iter());
        let steps = |axis: usize| {
            let (low, high) = (boundary.bbox_min[axis], boundary.bbox_max[axis]);
            (0..=((high - low) / 8.0) as usize).map(move |i| low + i as f32 * 8.0)
        };
        for (x, y) in steps(0).flat_map(|x| steps(1).map(move |y| (x, y))) {
            let point = super::super::space::to_physics(glam::Vec3::new(x, y, 0.0));
            if zones.inside([x, y]) != Some(boundary.section) || zone.missing_near(point, 21.2).next().is_none() {
                continue;
            }
            named += 1;
            let ground = |world: &CollisionWorld| world.ground(point[0], point[2], 2000.0, -500.0).is_some();
            if ground(&whole) && !ground(&zone) {
                bare.push((boundary.section, x, y));
            }
        }
    }
    println!("{named} places name a section their zone does not load; without ground there: {bare:?}");
    assert!(named > 0, "the installed map has such places");
    assert!(bare.is_empty(), "{} places lose their ground", bare.len());
}

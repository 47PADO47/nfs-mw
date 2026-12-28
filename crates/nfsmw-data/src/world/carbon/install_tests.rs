//! Checks against the installs: set `NFSMW_GAME_DIR` and `NFSC_GAME_DIR`.

use std::collections::{HashMap, HashSet};

use super::{CarbonCity, open_install, walls};
use crate::world::{DEFAULT_TRACK, WorldIndex, load_section};

#[test]
#[ignore = "needs both games (set NFSMW_GAME_DIR and NFSC_GAME_DIR)"]
fn every_section_of_the_city_reads_and_finds_its_models() {
    let Some(path) = std::env::var_os("NFSMW_GAME_DIR") else { return };
    let Some(carbon) = open_install(None).unwrap() else { return };
    let dir = game_install::GameDir::open(path).unwrap();
    let mut index = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    let rockport = index.clone();
    let sections = index.join(CarbonCity::load(&carbon).unwrap()).unwrap();
    assert_eq!(index.sections[..rockport.sections.len()], rockport.sections[..]);
    let first = rockport.sections.len();
    let all: Vec<_> = (first..index.sections.len()).map(|i| (i, sections.load(i).unwrap())).collect();
    let numbering = index.visible.numbering();
    let shared = |i: usize| !index.sections[i].is_spatial();
    let models: HashSet<u32> =
        all.iter().filter(|(i, _)| shared(*i)).flat_map(|(_, d)| d.solids.iter().map(|s| s.name_hash)).collect();
    let textures: HashSet<u32> =
        all.iter().filter(|(i, _)| shared(*i)).flat_map(|(_, d)| d.textures.iter().map(|t| t.name_hash)).collect();
    let (mut placed, mut bare, mut used, mut plain, mut packs) = (0, 0, 0, HashSet::new(), 0);
    let mut nameless = HashSet::new();
    let (rockports, mut pieces) = (walls::ROCKPORTS.map(blackbox_hash::bstring_hash), 0);
    let mut stream = dir.open_file(&rockport.stream_file).unwrap();
    let theirs: HashSet<u32> = rockport
        .shared()
        .flat_map(|i| load_section(&mut stream, i, &rockport.sections[i]).unwrap().solids)
        .map(|solid| solid.name_hash)
        .collect();
    assert!(
        rockports.iter().all(|key| theirs.contains(key)),
        "Rockport has the pieces of its walls in a section that is always there"
    );
    for (i, data) in all.iter().filter(|(i, _)| !shared(*i)) {
        let own: HashSet<u32> = data.solids.iter().map(|s| s.name_hash).collect();
        let pictures: HashSet<u32> = data.textures.iter().map(|t| t.name_hash).collect();
        packs += data.collision.len();
        for section in &data.scenery {
            let zone = section.section_number as i16;
            assert!([zone, numbering.far_of(zone)].contains(&index.sections[*i].number));
            for instance in &section.instances {
                let info = section.info_of(instance).expect("an instance names its info");
                if walls::is_barrier(info) {
                    pieces += usize::from(info.solid_keys == rockports);
                    continue;
                }
                placed += 1;
                let found = info.solid_keys.iter().any(|k| own.contains(k) || models.contains(k));
                bare += usize::from(!found);
                if !found {
                    nameless.insert(info.name.clone());
                }
            }
        }
        for hash in data.solids.iter().flat_map(|s| &s.texture_hashes) {
            used += 1;
            assert!(!walls::PICTURES.contains(hash), "a picture of the walls is used by something else");
            if !pictures.contains(hash) && !textures.contains(hash) {
                plain.insert(*hash);
            }
        }
    }
    println!("{placed} placed, {bare} without a model; {used} texture uses, {} missing; {packs} packs", plain.len());
    println!("without a model: {nameless:?}");
    // The files of Carbon have no model for 112 bins and pipes.
    assert!(placed > 50_000 && bare < 120);
    assert!(packs > 200);
    assert!(pieces > 1_000, "{pieces} pieces of wall");
    let (net, old) = (index.road_network.unwrap(), rockport.road_network.unwrap());
    assert_eq!(net.segments[..old.segments.len()], old.segments[..]);
}

/// A placed prop with a list of parts is drawn from that list. One whose list names a model the world does not have,
/// while the placement's own keys do, is solid and reflected but never drawn.
#[test]
#[ignore = "needs both games (set NFSMW_GAME_DIR and NFSC_GAME_DIR)"]
fn every_prop_of_the_city_is_drawn_from_a_model_it_has() {
    let Some(path) = std::env::var_os("NFSMW_GAME_DIR") else { return };
    let Some(carbon) = open_install(None).unwrap() else { return };
    let dir = game_install::GameDir::open(path).unwrap();
    let mut index = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    let first = index.sections.len();
    let sections = index.join(CarbonCity::load(&carbon).unwrap()).unwrap();
    let all: Vec<_> = (first..index.sections.len()).map(|i| (i, sections.load(i).unwrap())).collect();
    let shared: HashSet<u32> = all
        .iter()
        .filter(|(i, _)| !index.sections[*i].is_spatial())
        .flat_map(|(_, data)| data.solids.iter().map(|s| s.name_hash))
        .collect();
    let roots: std::collections::HashMap<u32, u32> =
        index.model_hierarchies.iter().map(|h| (h.name_hash, h.nodes[0].model_hash)).collect();
    let (mut checked, mut cars, mut missing) = (0, 0, std::collections::BTreeMap::new());
    for (_, data) in &all {
        let own: HashSet<u32> = data.solids.iter().map(|s| s.name_hash).collect();
        let has = |key: u32| own.contains(&key) || shared.contains(&key);
        for section in &data.scenery {
            for info in section.instances.iter().filter_map(|instance| section.info_of(instance)) {
                let Some(&root) = roots.get(&info.hierarchy_hash) else { continue };
                checked += 1;
                cars += usize::from(info.name.starts_with("XO_Carbody"));
                if root != 0 && !has(root) && has(info.solid_keys[0]) {
                    *missing.entry(info.name.clone()).or_insert(0) += 1;
                }
            }
        }
    }
    println!("{checked} placements with a list of parts, {cars} of them parked cars");
    assert!(cars > 100, "{cars}");
    assert!(missing.is_empty(), "never drawn: {missing:?}");
}

#[test]
#[ignore = "needs both games (set NFSMW_GAME_DIR and NFSC_GAME_DIR)"]
fn every_race_of_the_city_has_its_gates_and_its_walls() {
    let Some(carbon) = open_install(None).unwrap() else { return };
    let city = CarbonCity::load(&carbon).unwrap();
    let races = super::CityRaces::cached(&carbon).unwrap();
    assert_eq!(races.races.len(), 3);
    let felt: HashSet<u16> = city.collision.values().flat_map(|pack| &pack.instances).map(|i| i.group).collect();
    for race in &races.races {
        let gate = |key: u32| races.triggers.iter().find(|t| t.key == key).expect("a race's gate is read with it");
        let start = race.start.unwrap().position;
        assert!(start.z < -3000.0, "{} starts in Palmont: {start}", race.name);
        assert!(gate(race.finish.unwrap()).position.z < -3000.0);
        println!("{} {:?} {} laps, {} gates", race.name, race.race_type, race.laps, race.checkpoints.len());
        assert!(race.checkpoints.iter().all(|key| gate(*key).dimensions[1] > 20.0) && !race.checkpoints.is_empty());
        assert!(race.barriers.len() >= 12, "{:?}", race.barriers);
        // As in the game's own circuits and sprints: flares at the finish, nothing at a checkpoint.
        let shows = |key: u32| gate(key).particle_effect.as_deref().filter(|name| !name.is_empty());
        assert_eq!(race.finish.and_then(shows), Some("fxgame_flare_red"), "{}", race.name);
        assert!(race.checkpoints.iter().all(|key| shows(*key).is_none() && gate(*key).time_bonus == 0.0));
        for entry in &race.barriers {
            let hash = blackbox_hash::bstring_hash(entry.trim_start_matches('*'));
            let wall = city.walls.iter().find(|w| w.hash == hash).expect("a wall has its group");
            assert!(!wall.override_indexes.is_empty() && felt.contains(&wall.number), "{entry}");
        }
    }
}

/// A prop is known by the number of its placement, so two that stand at once must not share one: the later gets no body.
#[test]
#[ignore = "needs both games (set NFSMW_GAME_DIR and NFSC_GAME_DIR)"]
fn no_two_placements_of_the_two_cities_share_a_number() {
    let Some(path) = std::env::var_os("NFSMW_GAME_DIR") else { return };
    let Some(carbon) = open_install(None).unwrap() else { return };
    let dir = game_install::GameDir::open(path).unwrap();
    let mut index = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    let first = index.sections.len();
    let sections = index.join(CarbonCity::load(&carbon).unwrap()).unwrap();
    let mut stream = dir.open_file(&index.stream_file).unwrap();
    let mut owners = HashMap::<u32, usize>::new();
    let mut clashes = Vec::new();
    for (i, section) in index.sections.iter().enumerate() {
        let data = match i < first {
            true => load_section(&mut stream, i, section).unwrap(),
            false => sections.load(i).unwrap(),
        };
        for spawner in &data.spawners {
            if let Some(other) = owners.insert(spawner.unique_id, i) {
                clashes.push((other, i, spawner.unique_id));
            }
        }
    }
    let total = owners.len();
    // Which of them stand at once, zone by zone.
    let numbers: HashMap<i16, usize> = index.sections.iter().enumerate().map(|(i, s)| (s.number, i)).collect();
    let wanted: Vec<(i16, HashSet<usize>)> = index
        .visible
        .drivable
        .iter()
        .map(|zone| {
            let drawn = index.visible.sections_to_draw(zone.section).to_vec();
            let loaded = index.visible.sections_to_load(zone.section);
            (zone.section, drawn.iter().chain(&loaded).filter_map(|n| numbers.get(n).copied()).collect())
        })
        .collect();
    let name = |i: usize| index.sections[i].name.as_str();
    for (zone, tiles) in &wanted {
        let here: Vec<_> = clashes.iter().filter(|(a, b, _)| tiles.contains(a) && tiles.contains(b)).collect();
        if let Some(&&(a, b, id)) = here.first() {
            let zone = blackbox_streaming::Numbering::name(*zone);
            println!("zone {zone}: {} pairs stand at once, such as {} and {} ({id})", here.len(), name(a), name(b));
        }
    }
    let mut pairs: Vec<_> = clashes.iter().map(|&(a, b, _)| (name(a), name(b))).collect();
    pairs.sort_unstable();
    pairs.dedup();
    println!(
        "{total} numbers, {} shared, {} pairs of sections; with T6: {:?}",
        clashes.len(),
        pairs.len(),
        pairs.iter().filter(|p| p.0 == "T6").collect::<Vec<_>>()
    );
    assert!(clashes.is_empty(), "{} placements share a number with another", clashes.len());
}

#[test]
#[ignore = "needs both games (set NFSMW_GAME_DIR and NFSC_GAME_DIR)"]
fn the_rain_takes_every_roof_of_both_cities() {
    let Some(path) = std::env::var_os("NFSMW_GAME_DIR") else { return };
    let Some(carbon) = open_install(None).unwrap() else { return };
    let dir = game_install::GameDir::open(path).unwrap();
    let mut index = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    index.join(CarbonCity::load(&carbon).unwrap()).unwrap();
    let zones = index.track_zones.unwrap().zones;
    let roofs: Vec<_> = zones.iter().filter(|zone| [3, 4, 5, 7].contains(&zone.kind)).collect();
    let refused: Vec<_> = roofs
        .iter()
        .filter(|zone| !(3..=16).contains(&zone.polygon.len()))
        .map(|zone| (zone.kind, zone.position, zone.polygon.len()))
        .collect();
    assert!(roofs.len() > 6 && refused.is_empty(), "{} roofs, refused: {refused:?}", roofs.len());
}

//! Palmont's pursuit breakers from both installs: set `NFSMW_GAME_DIR` and `NFSC_GAME_DIR`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use blackbox_attrib::Database;

use super::*;
use crate::car::physics::PhysicsData;
use crate::world::carbon::{CarbonCity, open_install, place};
use crate::world::sequences::WorldEvent;
use crate::world::{DEFAULT_TRACK, PropCatalog};

/// One placed prop of a breaker in this world.
struct Placed {
    model: String,
    engine: String,
    /// Map space.
    at: [f32; 3],
    /// The largest cop zone it opens, when it opens one.
    zone: Option<(f32, f32)>,
    /// Pieces its engine spawns, and how many of them its model has both the art and the collision of.
    pieces: (usize, usize),
    /// Its model has a hierarchy of parts.
    parts: bool,
}

#[test]
#[ignore = "needs both games (set NFSMW_GAME_DIR and NFSC_GAME_DIR)"]
fn every_breaker_of_palmont_has_its_engine_parts_and_collision() {
    let Some(path) = std::env::var_os("NFSMW_GAME_DIR") else { return };
    let Some(carbon) = open_install(None).unwrap() else { return };
    let dir = GameDir::open(path).unwrap();
    let mut physics = PhysicsData::load(&dir).unwrap();
    let mut index = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    let own_keys: HashSet<u32> = index.sequences.iter().map(|(k, _)| k).collect();
    let first = index.sections.len();
    let city = CarbonCity::load(&carbon).unwrap();
    assert!(!city.breakers.engines.is_empty(), "no engines read");
    assert!(city.breakers.engines.keys().all(|k| !own_keys.contains(k)), "a new key meets one of Rockport's");
    let mw = physics.database();
    assert!(
        city.breakers
            .dynamics
            .keys()
            .all(|&k| mw.collection_by_key(blackbox_attrib::vlt_hash("smackable"), k).is_none()),
        "a new collection key meets one of Rockport's"
    );
    let soundless: HashSet<u32> = city.breakers.dynamics.values().map(|d| d.sound_profile).collect();
    let soundless: Vec<String> = soundless
        .into_iter()
        .filter(|&key| mw.collection_by_key(blackbox_attrib::vlt_hash("smackable"), key).is_none())
        .map(|key| format!("{key:08X}"))
        .collect();
    assert!(soundless.is_empty(), "no such collection here: {soundless:?}");
    let sections = index.join(city).unwrap();
    physics.set_sequences(index.sequences.clone());
    physics.set_joined_props(index.joined_props.clone());
    let catalog = PropCatalog::new(index.prop_bounds.clone(), physics.database())
        .with_hierarchies(index.model_hierarchies.clone())
        .with_joined(&index.joined_props);
    let mut placed = Vec::new();
    for i in first..index.sections.len() {
        let data = sections.load(i).unwrap();
        let mut names = HashMap::new();
        for section in &data.scenery {
            for hook in &section.override_hooks {
                let instance = &section.instances[usize::from(hook.instance_index)];
                let Some(info) = section.info_of(instance) else { continue };
                names.insert(u32::from(hook.override_index), (info.name.clone(), info.hierarchy_hash));
            }
        }
        for spawn in data.spawners.iter().filter(|s| index.joined_props.contains_key(&s.attributes)) {
            let (model, hierarchy) = names.get(&spawn.override_index).cloned().unwrap_or_default();
            placed.push(inspect(&catalog, &physics, (&model, hierarchy), spawn));
        }
    }
    let breakers: Vec<&Placed> = placed.iter().filter(|p| p.zone.is_some()).collect();
    let mut by_engine: BTreeMap<&str, Vec<&Placed>> = BTreeMap::new();
    for p in &breakers {
        by_engine.entry(&p.engine).or_default().push(p);
    }
    println!("{} placements of breakers' props, {} open a zone", placed.len(), breakers.len());
    for (engine, all) in &by_engine {
        for p in all {
            let [x, y, z] = p.at;
            let (radius, _) = p.zone.unwrap_or_default();
            println!(
                "  {engine:28} {:30} ({x:7.0} {y:6.0} {z:5.0}) zone {radius:4.0} m, pieces {:?}",
                p.model, p.pieces
            );
        }
    }
    let markers = &index.joined_markers;
    let icons =
        markers.get(&blackbox_hash::bstring_hash(crate::world::moment::ICON_MARKER)).cloned().unwrap_or_default();
    println!("{} icon markers; marker kinds: {:?}", icons.len(), markers.keys().collect::<Vec<_>>());
    let sites = sites(&breakers);
    println!("{} sites:", sites.len());
    for site in &sites {
        let at = site.iter().map(|p| glam::Vec3::from_array(p.at)).sum::<glam::Vec3>() / site.len() as f32;
        let icon = icons.iter().map(|m| m.position.truncate().distance(at.truncate())).fold(f32::INFINITY, f32::min);
        let engines: BTreeSet<&str> = site.iter().map(|p| p.engine.as_str()).collect();
        println!("  ({:7.0} {:6.0}) icon {icon:5.0} m away: {engines:?}", at.x, at.y);
    }
    // Every icon should stand at a breaker; the Getty statue's is the one Carbon gives no engine (see the spec).
    let orphans: Vec<_> = icons
        .iter()
        .map(|icon| icon.position.truncate())
        .filter(|&at| !breakers.iter().any(|p| glam::Vec3::from_array(p.at).truncate().distance(at) < 30.0))
        .collect();
    println!("icons without a breaker within 30 m: {orphans:?}");
    assert!(orphans.len() <= 1, "{} icons stand at no breaker", orphans.len());
    assert!(breakers.len() >= 70, "{} breakers", breakers.len());
    assert!(icons.len() >= 30);
    let broken: Vec<_> =
        breakers.iter().filter(|p| p.parts && p.pieces.0 > 0 && p.pieces.1 == 0).map(|p| &p.model).collect();
    assert!(broken.is_empty(), "breakers without a single piece of art and collision: {broken:?}");
    let partless: BTreeSet<_> = breakers.iter().filter(|p| !p.parts).map(|p| &p.model).collect();
    println!("models without parts (their engine opens the zone, no piece spawns): {partless:?}");
}

/// The breakers' props grouped into structures: those within 30 m of one another.
fn sites<'a>(placed: &[&'a Placed]) -> Vec<Vec<&'a Placed>> {
    let mut sites: Vec<Vec<&Placed>> = Vec::new();
    for p in placed {
        let near = |q: &&Placed| glam::Vec3::from_array(q.at).distance(glam::Vec3::from_array(p.at)) < 30.0;
        let (joined, rest): (Vec<_>, Vec<_>) = sites.into_iter().partition(|site| site.iter().any(near));
        let mut site: Vec<&Placed> = joined.into_iter().flatten().collect();
        site.push(p);
        sites = rest;
        sites.push(site);
    }
    sites
}

fn inspect(
    catalog: &PropCatalog,
    physics: &PhysicsData,
    (model, hierarchy): (&str, u32),
    spawn: &ObjectSpawner,
) -> Placed {
    let at = place::to_map(spawn.position);
    let shape = catalog.for_spawner(model, spawn);
    let dynamics = shape.as_ref().and_then(|s| s.dynamics.clone());
    let sequence = dynamics.as_ref().and_then(|d| physics.sequence(d.event_sequencer));
    let Some(sequence) = sequence else {
        return Placed { model: model.to_owned(), engine: "-".into(), at, zone: None, pieces: (0, 0), parts: false };
    };
    let engine = sequence.package.engines[sequence.engine].name.clone();
    let zone = sequence.breaker_profile().largest_stop();
    let hierarchy = catalog.hierarchy(hierarchy);
    let bounds = shape.and_then(|s| s.bounds.clone());
    let mut pieces = (0, 0);
    for event in sequence.events() {
        let Ok(WorldEvent::Fragment(fragment)) = WorldEvent::decode(event) else { continue };
        pieces.0 += 1;
        let art = hierarchy.as_ref().and_then(|h| h.find(fragment.part)).is_some();
        let collision = bounds.as_ref().is_some_and(|b| {
            b.nodes.first().is_some_and(|root| b.children(root).iter().any(|n| n.name_hash == fragment.collision))
        });
        pieces.1 += usize::from(art && collision);
    }
    let parts = hierarchy.is_some();
    Placed { model: model.to_owned(), engine, at, zone, pieces, parts }
}

#[test]
#[ignore = "needs NFS: Carbon (set NFSC_GAME_DIR)"]
fn carbons_breaker_collections_read_with_their_engines() {
    let Some(carbon) = open_install(None).unwrap() else { return };
    let db = Database::open(&carbon.read(ATTRIBUTES).unwrap()).unwrap();
    assert_eq!(smackables::engine(&db, blackbox_attrib::vlt_hash("gettystation")), Some(hash("gettystation_seq")));
    let meta = crate::read_unwrapped(&carbon, "TRACKS/L5RA.BUN").unwrap();
    let breakers = Breakers::load(&carbon, &meta).unwrap();
    let station = &breakers.dynamics[&own(blackbox_attrib::vlt_hash("gettystation"))];
    assert_eq!(station.event_sequencer, own(hash("gettystation_seq")));
    assert!(breakers.engines.contains_key(&station.event_sequencer));
    let events = breakers.engines.values().flat_map(|sequence| sequence.events());
    let unread: BTreeSet<u32> =
        events.filter(|event| WorldEvent::decode(event).is_err()).map(|event| event.id).collect();
    assert!(unread.is_empty(), "events this game cannot read: {unread:X?}");
}

fn hash(name: &str) -> u32 {
    blackbox_attrib::vlt_hash(name)
}

//! Break the upper bus station pane from the ramp using installed car and scenery shapes.

use super::*;
use crate::app::test_backend::NullBackend;
use crate::scenes::world::{
    drive::{STEP, walls::Impact},
    object_geometry::BodyGeometryFrame,
    resident::{Placed, SectionResources, place},
};
use blackbox_gfx::{Capabilities, GraphicsApi};
use blackbox_vehicle::{FlatGround, Vehicle};
use game_install::GameDir;
use nfsmw_data::world::{DEFAULT_TRACK, PropCatalog, SectionData, WorldIndex, parse_section};

fn section(dir: &GameDir, index: &WorldIndex, tile: usize) -> SectionData {
    let entry = &index.sections[tile];
    let bytes = dir.read_range(&index.stream_file, u64::from(entry.file_offset), entry.size as usize).unwrap();
    parse_section(tile, &bytes).unwrap()
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_bus_station_ramp_window_breaks_on_the_upper_exit() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
    let index = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    let mut data = PhysicsData::load(&dir).unwrap();
    data.set_sequences(index.sequences.clone());
    let catalog =
        PropCatalog::new(index.prop_bounds.clone(), data.database()).with_hierarchies(index.model_hierarchies.clone());
    let mut renderer = NullBackend::new(Capabilities::baseline("null", GraphicsApi::Vulkan));
    let empty = SectionResources::default();
    let mut shared = SectionResources::default();
    for tile in index.shared() {
        let section = section(&dir, &index, tile);
        shared.upload_textures(&mut renderer, &section);
        shared.upload_meshes(&mut renderer, &section, &empty);
    }

    let tile = index.by_name("I7").unwrap();
    let section = section(&dir, &index, tile);
    let mut own = SectionResources::default();
    own.upload_textures(&mut renderer, &section);
    own.upload_meshes(&mut renderer, &section, &shared);
    let (placed, _) = place(&section, &own, &shared, &catalog, &Default::default());
    for (name, count, frames) in
        [("XB_BusBacktGlsDoor1", 2, 2), ("XB_BusFrntGlsDoor1", 6, 0), ("XB_BusSideGlsDoor1", 4, 4)]
    {
        let door = placed.iter().find(|p| p.prop.as_ref().is_some_and(|s| s.name.starts_with(name))).unwrap();
        check_door(&data, tile, door.clone(), count, frames);
    }
    let mut window = placed
        .into_iter()
        .find(|p| p.prop.as_ref().is_some_and(|s| s.name.starts_with("XB_BusStationUpWindow")))
        .unwrap();
    for (speed, breaks) in [(0.6, false), (3.0, false), (8.0, true), (35.0, true)] {
        assert_eq!(cross_end(&data, tile, window.clone(), speed), breaks, "approach at {speed} m/s");
    }
    let mut world = PropWorld::default();
    world.add_tile(tile, std::slice::from_mut(&mut window));
    let id = window.prop_id;
    let physics = data.car("BMWM3GTR").unwrap();
    let geometry = &physics.geometry.as_ref().unwrap().body;
    let mut car = Vehicle::new(physics.spec);
    let direction = Vec3::NEG_X;
    let orientation = glam::Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    let at = window.bounds.center();
    let centre = Vec3::new(-at.y, at.z + 0.3, at.x);
    let velocity = direction * 40.0;
    let mut hit = false;
    let mut hit_section = false;
    let mut audio = Vec::new();
    for frame in 0..30 {
        world.begin_native(STEP);
        if !hit_section {
            let position = centre + direction * (40.0 * STEP * frame as f32 - 6.0);
            car.body_mut().place(position, orientation);
            car.body_mut().linear_velocity = velocity;
            let source = BodyGeometryFrame { geometry, previous: (position - velocity * STEP, orientation) };
            let mut impact = Impact::default();
            world.collide_vehicle(&mut car, Some(source), &mut impact);
            for sound in impact.sounds {
                if sound.identity == u64::from(id) {
                    hit = true;
                    continue;
                }
                hit_section |= world.fragments.contains_key(&(sound.identity as u32));
            }
        }
        world.resolve_native_pairs();
        world.finish_native(&FlatGround::new(150.0), STEP);
        world.update_scenery(&data);
        audio.extend(world.take_world_effect_audio());
    }
    assert!(hit, "the incoming car crosses the glass");
    assert!(hit_section, "the car must continue into the released central section");
    assert_eq!(world.fragments.len(), 5);
    assert!(world.hidden(id), "the intact window cannot remain in the reflection pass");
    let mut draws = Vec::new();
    assert!(world.model_instances(id, window.transform, &mut draws));
    assert!(draws.is_empty());
    assert_eq!(audio.iter().filter(|a| a.effect == vlt_hash("sfx_glass_shatter")).count(), 1);
    assert!(world.scenery.models[&id].hidden);
    assert!(!world.colliders[&id].collidable);
    own.release(&mut renderer);
    shared.release(&mut renderer);
}

/// Other windows share the sequence but have different branches and numbers of sections.
fn check_door(data: &PhysicsData, tile: usize, mut door: Placed, count: usize, frames: usize) {
    let mut world = PropWorld::default();
    world.add_tile(tile, std::slice::from_mut(&mut door));
    world.enqueue(door.prop_id, vlt_hash("WORLD_DETACHED"));
    world.update_scenery(data);
    assert_eq!(world.fragments.len(), count);
    let primary: Vec<_> = world.fragments.keys().copied().collect();
    for &id in &primary {
        let pane = &world.scenery.models[&id];
        let nodes = &pane.parts.as_ref().unwrap().hierarchy.nodes;
        assert_eq!(nodes[pane.render_root].parent, 0);
        world.contact_event(id, false, 10.0, 1.0, Some(true));
    }
    world.update_scenery(data);
    assert_eq!(world.fragments.len(), count + frames);
    for id in world.fragments.keys().filter(|id| !primary.contains(id)) {
        let piece = &world.scenery.models[id];
        let nodes = &piece.parts.as_ref().unwrap().hierarchy.nodes;
        let parent = usize::from(nodes[piece.render_root].parent);
        assert!(primary.iter().any(|id| world.scenery.models[id].render_root == parent));
    }
}

/// The car enters the large activation box before reaching the offset glass. At walking pace
/// that simulation ends before contact. At speed the same path must release all five sections.
fn cross_end(data: &PhysicsData, tile: usize, mut window: Placed, speed: f32) -> bool {
    let mut world = PropWorld::default();
    world.add_tile(tile, std::slice::from_mut(&mut window));
    let physics = data.car("911turbo").unwrap();
    let geometry = &physics.geometry.as_ref().unwrap().body;
    let mut car = Vehicle::new(physics.spec);
    let orientation = glam::Quat::from_rotation_y(-91.33_f32.to_radians());
    let velocity = orientation * Vec3::Z * speed;
    let start = Vec3::new(-1404.0, 154.6, 2105.64);
    let ground = FlatGround::new(153.88);
    let mut previous = start;
    let mut sections = Vec::new();
    for frame in 0..=(7.0 / (speed * STEP)).ceil() as usize {
        world.begin_native(STEP);
        let position = start + velocity * (STEP * frame as f32);
        car.body_mut().place(position, orientation);
        car.body_mut().linear_velocity = velocity;
        let source = BodyGeometryFrame { geometry, previous: (previous, orientation) };
        world.collide_vehicle(&mut car, Some(source), &mut Impact::default());
        world.resolve_native_pairs();
        world.finish_native(&ground, STEP);
        world.update_scenery(data);
        world.update_lifetimes(&ground, Mat4::IDENTITY, STEP);
        if !sections.is_empty() {
            assert_eq!(sections.iter().filter(|&&id| world.hidden(id)).count(), 1);
            assert_eq!(world.fragments.len(), 6, "the end section leaves one smaller piece");
            let pane = sections.iter().copied().find(|&id| world.hidden(id)).unwrap();
            let remnant = world.fragments.keys().copied().find(|id| !sections.contains(id)).unwrap();
            let pane = &world.scenery.models[&pane];
            let remnant = &world.scenery.models[&remnant];
            let nodes = &pane.parts.as_ref().unwrap().hierarchy.nodes;
            let frame = &nodes[remnant.render_root];
            assert_eq!(usize::from(frame.parent), pane.render_root);
            assert_eq!(frame.name_hash, nodes[pane.render_root].name_hash);
            assert_ne!(frame.model_hash, nodes[pane.render_root].model_hash);
            return true;
        }
        if world.hidden(window.prop_id) {
            sections.extend(world.fragments.keys().copied());
            assert_eq!(sections.len(), 5);
        }
        previous = position;
    }
    false
}

#[test]
fn a_repeated_part_name_is_local_to_the_pane_that_broke() {
    use blackbox_scenery::ModelNode;
    let node = |name_hash, parent, first_child, child_count| ModelNode {
        name_hash,
        model_hash: 0,
        parent,
        first_child,
        child_count,
        flags: 1,
    };
    let parts = ModelParts {
        hierarchy: Arc::new(ModelHierarchy {
            name_hash: 1,
            nodes: vec![node(0, 255, 1, 2), node(7, 0, 3, 1), node(8, 0, 4, 1), node(7, 1, 5, 0), node(7, 2, 5, 0)],
        }),
        meshes: BTreeMap::new(),
        available: BTreeSet::new(),
    };
    assert_eq!(parts.fragment_root(0, 7), Some(1));
    assert_eq!(parts.fragment_root(1, 7), Some(3));
    assert_eq!(parts.fragment_root(2, 7), Some(4));
    assert_eq!(parts.fragment_root(1, 8), None);
    assert_eq!(parts.fragment_root(3, 7), None);
}

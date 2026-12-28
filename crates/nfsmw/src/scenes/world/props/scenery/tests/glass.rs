//! Break the upper bus station pane from the ramp using installed car and scenery shapes.

use super::*;
use crate::app::test_backend::NullBackend;
use crate::scenes::world::{
    drive::{STEP, walls::Impact},
    object_geometry::BodyGeometryFrame,
    resident::{SectionResources, place},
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
    let mut window = placed
        .into_iter()
        .find(|p| p.prop.as_ref().is_some_and(|s| s.name.starts_with("XB_BusStationUpWindow")))
        .unwrap();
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

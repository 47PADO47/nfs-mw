//! Traffic brakes for the construction supports before it can throw a barrel into one.

use super::*;
use crate::scenes::world::ai::car::{AiCar, Ctx, Role, Start};
use crate::scenes::world::ai::traffic::Cruise;
use crate::scenes::world::resident::Placed;
use blackbox_roads::{RoadNav, SegmentIndex, SplitMix};
use blackbox_scenery::{layout::MOST_WANTED, read_object_spawners};
use nfsmw_data::world::PropCatalog;

fn scaffold(dir: &GameDir, index: &WorldIndex, data: &PhysicsData) -> Vec<Placed> {
    let catalog = PropCatalog::new(index.prop_bounds.clone(), data.database());
    let mut placed = Vec::new();
    let centre = Vec3::new(-766.0, 126.0, 2137.0);
    for section in &index.sections {
        if !section.is_spatial() || section.distance_to(centre.z, -centre.x) > 100.0 {
            continue;
        }
        let bytes = dir.read_range(&index.stream_file, u64::from(section.file_offset), section.size as usize).unwrap();
        for spawn in read_object_spawners(&bytes, &MOST_WANTED.spawners).unwrap() {
            let at = Vec3::from_array(spawn.position);
            if at.distance(centre) > 35.0 {
                continue;
            }
            // Only the physics placement is needed. Bounds and attributes come from the spawner's keys.
            let Some(shape) = catalog.for_spawner("", &spawn) else { continue };
            let mut p = Placed::prop_only(glam::Mat4::from_translation(space::to_render(spawn.position)), shape);
            p.spawner = Some(spawn);
            placed.push(p);
        }
    }
    placed
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_scaffold_driving_brakes_before_the_fallen_barrel() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let index = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    let net = index.road_network.as_ref().unwrap();
    let segments = SegmentIndex::build(net);
    let mut data = PhysicsData::load(&dir).unwrap();
    data.set_sequences(index.sequences.clone());
    let mut placed = scaffold(&dir, &index, &data);
    let mut renderer = NullBackend::new(Capabilities::baseline("null", GraphicsApi::Vulkan));
    let wagon = model(&dir, &data, "trafstwag", &mut renderer);
    // Project the same upstream request as the PC run and let the normal spawn code select a lane.
    let mut nav = RoadNav::traffic();
    let mut rng = SplitMix(13);
    let probe = Vec3::new(-717.23, 116.99, 2039.29);
    assert!(nav.init_at_point(net, &segments, probe, Vec3::new(-0.27, 0.0, 0.96), false));
    assert!(nav.can_traffic_spawn(net, &mut rng));
    assert_eq!(nav.segment, 1836);
    let position = space::to_render(nav.position.to_array());
    let forward = space::to_render(nav.forward.to_array());
    let spawn = Spawn { position, heading: forward.y.atan2(forward.x) };
    let collision = collision(&dir, &index, spawn);
    let ground = WorldGround { collision: &collision, surfaces: &data.surfaces };
    nav.half_width = wagon.physics.spec.dimension.x;
    nav.enable_trail(net);
    nav.advance_with_lookahead(net, 30.0, Vec3::ZERO, 30.0, &mut rng);
    let start = Start { stagger: 0, speed: Cruise::default().street * 0.75, cruise: Cruise::default(), patrol: false };
    let mut car = AiCar::place(&wagon, Role::Traffic, nav, spawn, start, &ground).unwrap();
    let mut props = PropWorld::default();
    props.add_tile(0, &mut placed);
    let mut braked = false;
    for _ in 0..720 {
        props.step(&ground, STEP);
        let mut bodies = vec![(car.avoidable(), false)];
        let mut radii = Vec::new();
        props.append_traffic_obstacles(&mut bodies, &mut radii);
        assert_eq!(bodies.len(), 4, "wagon and three supports");
        let mut ctx = Ctx {
            net,
            index: &segments,
            rng: &mut rng,
            bodies: &bodies,
            radii: &radii,
            me: 0,
            player: None,
            aims: &[],
            slotted: &[],
            lights: None,
        };
        car.step(&mut ctx, &collision, &mut props, &data.surfaces);
        car.sync_contacts();
        assert!(props.update_scenery(&data).is_empty(), "traffic triggered a breaker");
        let body = car.body();
        braked |= (754.0..766.0).contains(&-body.position.x) && body.velocity.length() < 5.0;
    }
    assert!(braked, "the wagon must reach the bend and slow down before the fallen barrel");
}

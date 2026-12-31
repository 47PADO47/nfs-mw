use super::*;

#[test]
fn prop_drag_uses_the_velocity_after_ground_response() {
    let mut placed = placement(501, Vec3::Y * 0.45, 100.0, false, 0.0);
    let shape = Arc::make_mut(placed.prop.as_mut().unwrap());
    Arc::make_mut(shape.dynamics.as_mut().unwrap()).body.drag = Vec3::ONE;
    let mut world = PropWorld::default();
    world.add_tile(1, std::slice::from_mut(&mut placed));
    let body = world.colliders.get_mut(&placed.prop_id).unwrap().body.as_mut().unwrap();
    body.rigid.wake();
    body.rigid.linear_velocity = Vec3::new(30.0, -4.0, 0.0);
    world.begin_native(1.0 / 60.0);
    let before = world.colliders[&placed.prop_id].body.as_ref().unwrap().rigid.linear_velocity;
    world.resolve_native_pairs();
    world.finish_native(&FlatGround::new(0.0), 1.0 / 60.0);
    let body = &world.colliders[&placed.prop_id].body.as_ref().unwrap().rigid;
    assert!((body.linear_velocity - before).length() > 1.0, "the fixture must produce a ground impulse");
    let mut expected = body.clone();
    let force = expected.pending_force();
    expected.apply_drag();
    let drag = expected.pending_force() - force;
    assert!(drag.x.abs() > 0.01, "the fixture must retain horizontal drag");
    assert!((body.pending_force().x - drag.x).abs() < 0.001, "drag must use the corrected body velocity");
}

#[test]
fn prop_begin_only_integrates_and_the_shared_pair_pass_resolves_contacts() {
    let mut placed = [
        placement(502, Vec3::new(-0.48, 3.0, 0.0), 100.0, false, 0.0),
        placement(503, Vec3::new(0.48, 3.0, 0.0), 100.0, false, 0.0),
    ];
    let mut world = PropWorld::default();
    world.add_tile(1, &mut placed);
    for (placed, speed) in placed.iter().zip([3.0, -3.0]) {
        let prop = world.colliders.get_mut(&placed.prop_id).unwrap().body.as_mut().unwrap();
        prop.rigid.wake();
        prop.rigid.linear_velocity = Vec3::X * speed;
    }
    world.begin_native(1.0 / 60.0);
    assert!(placed.iter().all(|p| !world.colliders[&p.prop_id].body.as_ref().unwrap().object_contact));
    world.resolve_native_pairs();
    assert!(placed.iter().all(|p| world.colliders[&p.prop_id].body.as_ref().unwrap().object_contact));
    let velocity = world.colliders[&placed[0].prop_id].body.as_ref().unwrap().rigid.linear_velocity;
    assert!(velocity.x < 3.0, "the deferred pair pass must resolve its approaching contact");
}

#[test]
fn resting_prop_clears_its_last_support_impulse_before_the_next_pair_pass() {
    let mut placed = placement(504, Vec3::Y * 0.5, 100.0, false, 0.0);
    let mut world = PropWorld::default();
    world.add_tile(1, std::slice::from_mut(&mut placed));
    let body = &mut world.colliders.get_mut(&placed.prop_id).unwrap().body.as_mut().unwrap().rigid;
    let at = body.position;
    body.wake();
    body.begin_frame(1.0 / 60.0);
    body.linear_velocity = Vec3::X * 0.01;
    body.angular_velocity = Vec3::Z * 0.01;
    assert_ne!(body.pending_force(), Vec3::ZERO);
    assert_eq!(body.update_sleep(4), BodyState::Asleep);
    world.begin_native(1.0 / 60.0);
    let body = &world.colliders[&placed.prop_id].body.as_ref().unwrap().rigid;
    assert_eq!(body.position, at);
    assert_eq!(body.point_velocity(at + Vec3::X), Vec3::ZERO);
    assert_eq!(body.pending_force(), Vec3::ZERO);
    assert_eq!(body.state, BodyState::Asleep);
    assert!(world.active_scratch.is_empty());
}

#[test]
fn loose_prop_corners_stay_on_the_floor_under_an_overlapping_step() {
    use crate::scenes::world::drive::WorldGround;
    use blackbox_collision::{Article, CollisionPack, CollisionWorld, Instance, PackedVert, STRIP_UP_FACING, Strip};
    use nfsmw_data::car::physics::SurfaceTable;

    // A flat floor covers the whole box. A ledge 25 cm above it reaches over the right corners only.
    let triangle = |y, points: [(i16, i16); 3]| Strip {
        center: [0.0; 3],
        radius: 5.0,
        flags: STRIP_UP_FACING,
        verts: points.into_iter().map(|(x, z)| PackedVert { x, y, z, surface: 0, flags: 0 }).collect(),
    };
    let mut collision = CollisionWorld::default();
    collision.insert(CollisionPack {
        section: 1,
        instances: vec![Instance {
            row_x: [1.0, 0.0, 0.0],
            row_z: [0.0, 0.0, 1.0],
            translation: [0.0; 3],
            half_width: 5.0,
            half_height: 2.0,
            half_length: 5.0,
            radius: 8.0,
            iter_stamp: 0,
            flags: 0,
            group: 0,
            article: 0,
        }],
        articles: vec![Article {
            strips: vec![
                triangle(0, [(-384, -384), (384, -384), (0, 384)]),
                triangle(32, [(8, -256), (256, -256), (8, 256)]),
            ],
            barriers: vec![],
            surfaces: vec![0],
            intermediate_object: 0,
            flags: 0,
        }],
        objects: vec![],
    });
    let ground = WorldGround { collision: &collision, surfaces: &SurfaceTable::default() };
    let hit = ground.hit(Vec3::new(0.5, 0.45, 0.5), Vec3::NEG_Y, 0.5).unwrap();
    assert!((hit.distance - 0.2).abs() < 0.001, "a separate corner ray would hit the ledge");
    let mut placed = placement(505, Vec3::Y * 0.45, 100.0, false, 0.0);
    let mut props = PropWorld::default();
    props.add_tile(0, std::slice::from_mut(&mut placed));
    let id = placed.prop_id;
    props.colliders.get_mut(&id).unwrap().body.as_mut().unwrap().rigid.wake();
    props.finish_native_world(&ground, 1.0 / 60.0);
    let body = &props.colliders[&id].body.as_ref().unwrap().rigid;
    assert!((body.position.y - 0.5).abs() < 0.001, "the floor should support all four corners");
    assert_eq!(body.state, BodyState::Asleep);
}

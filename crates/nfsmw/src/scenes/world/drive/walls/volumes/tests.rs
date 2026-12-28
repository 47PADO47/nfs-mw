use blackbox_collision::{Article, Barrier, BodyGeometry, BodyPrimitive, CollisionPack, Instance};
use blackbox_vehicle::VehicleSpec;
use glam::Quat;

use super::*;

/// A barrier across the road at z = 0 whose front faces -z, in scenery group `group`.
fn world(flags: u8, group: u16) -> CollisionWorld {
    let mut world = CollisionWorld::default();
    world.insert(CollisionPack {
        section: 1,
        instances: vec![Instance {
            row_x: [1.0, 0.0, 0.0],
            row_z: [0.0, 0.0, 1.0],
            translation: [0.0; 3],
            half_width: 10.0,
            half_height: 10.0,
            half_length: 10.0,
            radius: 20.0,
            iter_stamp: 0,
            flags: 0,
            group,
            article: 0,
        }],
        articles: vec![Article {
            strips: vec![],
            barriers: vec![Barrier { p0: [-5.0, 0.0, 0.0], p1: [5.0, 10.0, 0.0], surface: 0, flags, inv_xz_len: 0.1 }],
            surfaces: vec![0],
            intermediate_object: 0,
            flags: 0,
        }],
        objects: vec![],
    });
    if group != 0 {
        world.set_group_enabled(group, true);
    }
    world
}

fn shape(shape: Shape, centre: Vec3, half: Vec3) -> BodyPrimitive {
    let flags = bounds_flags::PRIM_VS_WORLD;
    BodyPrimitive { name: 0, centre, rotation: Quat::IDENTITY, half, shape, flags, surface: 0 }
}

struct Run {
    vehicle: Vehicle,
    impact: Impact,
}

/// One step of a car that moved `speed / 60` m along z and stands at `z` now.
fn run(primitives: Vec<BodyPrimitive>, z: f32, speed: f32, collision: &CollisionWorld, exclusion: u16) -> Run {
    let mut vehicle = Vehicle::new(VehicleSpec::example());
    let position = Vec3::new(0.0, 5.0, z);
    vehicle.body_mut().place(position, Quat::IDENTITY);
    vehicle.body_mut().linear_velocity = Vec3::Z * speed;
    let geometry = BodyGeometry { primitives, ..BodyGeometry::default() };
    let previous = (position - Vec3::Z * speed / 60.0, vehicle.body().orientation);
    let frame = BodyGeometryFrame { geometry: &geometry, previous };
    let walls = WallSpec { friction: [0.4, 0.3], elasticity: Vec3::splat(0.3), moment_scale: Vec3::ONE };
    let mut impact = Impact::default();
    let volumes = BodyVolumes { frame, collision, exclusion };
    resolve_volumes(&mut vehicle, &volumes, &walls, &|_| 1.0, true, &mut impact);
    Run { vehicle, impact }
}

fn box_body() -> Vec<BodyPrimitive> {
    vec![shape(Shape::Box, Vec3::ZERO, Vec3::new(0.9, 0.4, 2.0))]
}

#[test]
fn the_body_leaves_the_barrier_before_it_answers_it() {
    let hit = run(box_body(), -1.8, 20.0, &world(0, 0), 0);
    assert!((hit.vehicle.body().position.z + 2.0).abs() < 1e-4);
    assert!(hit.vehicle.body().linear_velocity.z < 1.0);
    assert_eq!((hit.impact.rigid, hit.impact.visuals.len(), hit.impact.sounds.len()), (1, 1, 1));
    assert!(hit.impact.front && hit.impact.impulse > 0.0);
    assert!(hit.impact.visuals[0].velocity.z > 19.0, "the contact is reported with the speed before the answer");
    assert!(run(box_body(), -2.1, 20.0, &world(0, 0), 0).impact.contacts.is_empty());
}

#[test]
fn a_ball_at_the_corner_meets_the_barrier_before_the_box_and_turns_the_car() {
    let mut primitives = box_body();
    primitives.push(shape(Shape::Sphere, Vec3::new(0.7, 0.0, 2.0), Vec3::splat(0.3)));
    let hit = run(primitives, -2.2, 20.0, &world(0, 0), 0);
    assert_eq!(hit.impact.rigid, 1);
    assert!((hit.vehicle.body().position.z + 2.3).abs() < 1e-4);
    assert!(hit.vehicle.body().angular_velocity.y.abs() > 0.1);
}

#[test]
fn every_shape_in_the_barrier_answers_it_from_the_corrected_body() {
    let ball = |x: f32, reach: f32| shape(Shape::Sphere, Vec3::new(x, 0.0, reach), Vec3::splat(0.3));
    // The second ball reaches farther: it is still in after the first pushed the car out. The third no longer is.
    let hit = run(vec![ball(0.7, 1.9), ball(-0.7, 2.0), ball(0.0, 1.95)], -2.0, 20.0, &world(0, 0), 0);
    assert_eq!(hit.impact.rigid, 2);
    assert!((hit.vehicle.body().position.z + 2.3).abs() < 1e-4);
}

#[test]
fn only_a_box_meets_the_back_of_a_two_sided_barrier() {
    for (flags, kind, stops) in
        [(0, Shape::Box, false), (BARRIER_TWO_SIDED, Shape::Box, true), (BARRIER_TWO_SIDED, Shape::Sphere, false)]
    {
        let body = vec![shape(kind, Vec3::ZERO, Vec3::splat(0.5))];
        assert_eq!(run(body, 0.3, -20.0, &world(flags, 0), 0).impact.rigid > 0, stops, "{flags} {kind:?}");
    }
}

#[test]
fn the_walls_of_a_race_stop_only_the_drivers_they_are_for() {
    let walls = world(0x40, 7);
    assert_eq!(run(box_body(), -1.8, 20.0, &walls, 0).impact.rigid, 1);
    assert_eq!(run(box_body(), -1.8, 20.0, &walls, 0x40).impact.rigid, 0);
}

#[test]
fn a_shape_that_is_not_for_the_world_passes() {
    let mut body = box_body();
    body[0].flags = bounds_flags::PRIM_VS_OBJECTS;
    assert_eq!(run(body, -1.8, 20.0, &world(0, 0), 0).impact.rigid, 0);
}

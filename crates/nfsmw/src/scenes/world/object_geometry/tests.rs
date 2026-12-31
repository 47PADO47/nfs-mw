use blackbox_vehicle::rigid_body::RigidBodySpec;

use super::*;

#[test]
fn primitive_travel_includes_body_rotation_and_reverse_dispatch_flips_the_normal() {
    let mut body = RigidBody::new(100.0, Vec3::ONE, Vec3::ONE, RigidBodySpec::default());
    body.place(Vec3::ZERO, Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
    let geometry = BodyGeometry {
        primitives: vec![BodyPrimitive {
            name: 0,
            centre: Vec3::X,
            rotation: Quat::IDENTITY,
            half: Vec3::splat(0.5),
            shape: Shape::Sphere,
            flags: bounds_flags::PRIM_VS_OBJECTS,
            surface: 0,
        }],
        ..Default::default()
    };
    let shapes =
        object_shapes(&body, Some(BodyGeometryFrame { geometry: &geometry, previous: (Vec3::ZERO, Quat::IDENTITY) }));
    assert!(shapes[0].travel.distance(Vec3::new(-1.0, 0.0, -1.0)) < 1e-6);
    let sphere = ObjectGeometry {
        bounds: Obb { centre: Vec3::X * 1.4, half: Vec3::splat(0.5), axes: Mat3::IDENTITY },
        shape: Shape::Sphere,
        travel: Vec3::ZERO,
        surface: 0,
    };
    let b = ObjectGeometry {
        bounds: Obb { centre: Vec3::ZERO, half: Vec3::ONE, axes: Mat3::IDENTITY },
        shape: Shape::Box,
        travel: Vec3::ZERO,
        surface: 0,
    };
    let ab = sphere.contact(&b).unwrap();
    let ba = b.contact(&sphere).unwrap();
    assert_eq!(ab.normal, -ba.normal);
    assert_eq!(ab.point, ba.point);
    assert_eq!(ab.overlap, ba.overlap);
}

#[test]
fn a_falling_box_meets_the_track_ledge_without_a_barrier_pack() {
    let mut grid = blackbox_collision::Grid::empty([-8.0; 2], 16.0, 1, 1);
    grid.track_boxes.push(blackbox_collision::TrackBox {
        centre: [0.0; 3],
        axes: Mat3::IDENTITY.to_cols_array_2d(),
        half: [4.0, 0.05, 2.0],
    });
    let world = blackbox_collision::CollisionWorld::new(Some(grid));
    let geometry = BodyGeometry {
        primitives: vec![BodyPrimitive {
            name: 0,
            centre: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            half: Vec3::splat(0.5),
            shape: Shape::Box,
            flags: bounds_flags::PRIM_VS_WORLD,
            surface: 0,
        }],
        ..Default::default()
    };
    let frame = BodyGeometryFrame { geometry: &geometry, previous: (Vec3::Y, Quat::IDENTITY) };
    let mut hits = Vec::new();
    visit_world_contacts(
        frame,
        (Vec3::Y * 0.4, Quat::IDENTITY),
        &world,
        &[],
        |_, _, _| false,
        |hit, barrier| {
            assert!(barrier.is_none());
            hits.push(hit);
        },
    );
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].normal, Vec3::Y);
    assert!((hits[0].overlap - 0.15).abs() < 1e-5);
}

#[test]
fn a_second_wall_uses_the_start_of_the_step_after_the_first_push() {
    let wall = |z| WorldBarrier {
        barrier: blackbox_collision::Barrier {
            p0: [2.0, 0.0, z],
            p1: [-2.0, 4.0, z],
            surface: 0,
            flags: 0,
            inv_xz_len: 0.25,
        },
        normal: Vec3::Z.to_array(),
        distance_sq: 0.0,
        surface_hash: 0,
        section: 0,
        instance: 0,
        group: 0,
    };
    let geometry = BodyGeometry {
        primitives: vec![BodyPrimitive {
            name: 0,
            centre: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            half: Vec3::splat(0.5),
            shape: Shape::Box,
            flags: bounds_flags::PRIM_VS_WORLD,
            surface: 0,
        }],
        ..Default::default()
    };
    // Start between two two-sided walls. Each wall must push back toward the starting side.
    let pose = |z| (Vec3::new(0.0, 2.0, z), Quat::IDENTITY);
    let frame = BodyGeometryFrame { geometry: &geometry, previous: pose(-0.05) };
    let mut normals = Vec::new();
    visit_world_contacts(
        frame,
        pose(0.05),
        &blackbox_collision::CollisionWorld::default(),
        &[wall(0.0), wall(-0.1)],
        |_, _, _| true,
        |hit, _| normals.push(hit.normal),
    );
    assert_eq!(normals, [Vec3::NEG_Z, Vec3::Z]);
}

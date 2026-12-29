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

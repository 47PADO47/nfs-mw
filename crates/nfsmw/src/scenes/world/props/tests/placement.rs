//! Authored pivot placement is distinct from the unit rotation used by rigid physics.

use super::*;

#[test]
fn traffic_grazing_a_tipped_prop_must_reach_its_activation_box() {
    let mut vehicle = car(15.0);
    let centre = vehicle.position();
    let side = vehicle.body().dimension().x;
    let mut placed = placement(3, centre + Vec3::X * (side + 0.25), 100.0, false, 0.0);
    placed.spawner.as_mut().unwrap().orientation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2).to_array();
    let mut world = PropWorld::default();
    world.add_tile(0, std::slice::from_mut(&mut placed));
    let prop = world.colliders[&placed.prop_id].body.as_ref().unwrap();
    let car_box = contact::shape(vehicle.body(), None, 0).unwrap();
    let physical = contact::shape(&prop.rigid, Some(prop.geometry_frame()), 0).unwrap();
    assert!(car_box.contact(&physical).is_some());
    assert!(!contact::enters_trigger(vehicle.body(), None, prop));
    vehicle.body_mut().place(centre + Vec3::X * 0.5, Quat::IDENTITY);
    assert!(contact::enters_trigger(vehicle.body(), None, prop));
}

#[test]
fn stored_spawner_quaternion_places_root_without_normalizing_its_offset() {
    let at = Vec3::new(5.0, 0.0, 7.0);
    // Hand-computed matrix expansions, covering subunit, superunit and three-axis rotations.
    let cases = [
        ([0.0, 0.0, 0.0, 1.0], Vec3::new(1.0, 2.0, 3.0)),
        ([0.0, 0.5, 0.0, 0.5], Vec3::new(2.0, 2.0, 1.0)),
        ([0.0, 1.0, 0.0, 1.0], Vec3::new(5.0, 2.0, -5.0)),
        ([0.25, -0.25, 0.25, 0.25], Vec3::new(0.25, 0.75, 2.5)),
        ([-0.25, 0.25, -0.25, -0.25], Vec3::new(0.25, 0.75, 2.5)),
    ];
    for (orientation, offset) in cases {
        let mut p = placement(1, at, 100.0, false, 0.0);
        p.spawner.as_mut().unwrap().orientation = orientation;
        p.transform = Mat4::from_scale_rotation_translation(
            Vec3::new(2.0, 1.5, 0.8),
            Quat::from_rotation_z(0.3),
            space::to_render(at.to_array()),
        );
        let shape = Arc::make_mut(p.prop.as_mut().unwrap());
        Arc::make_mut(shape.bounds.as_mut().unwrap()).nodes[0].pivot = [1.0, 2.0, 3.0];
        let spec = shape.dynamics.as_ref().unwrap();
        let mut body =
            PropBody::new(p.spawner.as_ref().unwrap(), shape.bounds.as_ref().unwrap(), spec, p.transform).unwrap();
        assert!(body.rigid.position.distance(at + offset) < 1e-5, "stored quaternion {orientation:?}");
        assert!((body.rigid.orientation.length_squared() - 1.0).abs() < 1e-5);
        let primitive = body.obb(&body.geometry.primitives[0]);
        assert!(primitive.centre.distance(at + offset) < 1e-5);
        let identity = primitive.axes.transpose() * primitive.axes;
        assert!(identity.abs_diff_eq(glam::Mat3::IDENTITY, 1e-5));
        for alpha in [0.0, 0.5, 1.0] {
            assert!(body.transform(alpha).abs_diff_eq(p.transform, 1e-5), "the initial mesh must not move");
        }
        let resting = body.transform(0.0);
        assert!((0..100).all(|step| body.transform(step as f32 * 0.01) == resting), "a resting body keeps its bits");
        body.rigid.position += Vec3::splat(10.0);
        body.restore(spec);
        assert!(body.rigid.position.distance(at + offset) < 1e-5, "restoration retains the authored centre");
    }
}

#[test]
fn an_offset_primitive_can_be_hit_after_the_car_has_left_the_trigger() {
    let mut vehicle = car(15.0);
    let at = vehicle.position();
    let mut placed = placement(4, at, 100.0, false, 150.0);
    let mut world = PropWorld::default();
    world.add_tile(0, std::slice::from_mut(&mut placed));
    let id = placed.prop_id;
    let prop = world.colliders.get_mut(&id).unwrap().body.as_mut().unwrap();
    prop.geometry.primitives[0].centre = Vec3::Z * 6.0;
    world.regrid(id);
    let mut impact = Impact::default();
    world.collide_vehicle(&mut vehicle, None, &mut impact);
    assert!(impact.contacts.is_empty(), "entering the trigger alone is not an impact");
    let prop = world.colliders[&id].body.as_ref().unwrap();
    assert!(prop.lifetime.active && prop.attached, "the trigger must be in the grid and start simulation");
    let distance = 6.0 - vehicle.body().dimension().z - 0.3;
    let hit = at + Vec3::Z * distance;
    vehicle.body_mut().place(hit, Quat::IDENTITY);
    vehicle.body_mut().linear_velocity = Vec3::Z * 15.0;
    let prop = world.colliders[&id].body.as_ref().unwrap();
    assert!(!contact::enters_trigger(vehicle.body(), None, prop));
    world.collide_vehicle(&mut vehicle, None, &mut impact);
    assert!(!impact.contacts.is_empty());
    assert!(!world.colliders[&id].body.as_ref().unwrap().attached);
    world.restore_all();
    vehicle.body_mut().place(hit, Quat::IDENTITY);
    vehicle.body_mut().linear_velocity = Vec3::Z * 15.0;
    let mut fresh = Impact::default();
    world.collide_vehicle(&mut vehicle, None, &mut fresh);
    assert!(fresh.contacts.is_empty(), "restoring the placement must re-arm the trigger");
}

#[test]
fn trigger_predicts_translation_but_keeps_the_starting_axes() {
    let vehicle = car(15.0);
    let centre = vehicle.position();
    let half = vehicle.body().dimension();
    let mut placed = placement(4, centre + Vec3::Z * (half.z + 0.25), 100.0, false, 0.0);
    let mut world = PropWorld::default();
    world.add_tile(0, std::slice::from_mut(&mut placed));
    let prop = world.colliders[&placed.prop_id].body.as_ref().unwrap();
    let sweep = |orientation, travel| VehicleSweep {
        frame: BodyGeometryFrame { geometry: &prop.geometry, previous: (centre, orientation) },
        travel,
    };
    let entered = |orientation, travel| contact::enters_trigger(vehicle.body(), Some(sweep(orientation, travel)), prop);
    assert!(entered(Quat::IDENTITY, Vec3::ZERO));
    assert!(!entered(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2), Vec3::ZERO));
    assert!(!entered(Quat::IDENTITY, -Vec3::Z));
}

#[test]
fn an_internal_centre_marker_overrides_the_primitive_average_only_for_its_parent() {
    let mut placed = placement(4, Vec3::Y, 100.0, false, 0.0);
    let shape = Arc::make_mut(placed.prop.as_mut().unwrap());
    let bounds = Arc::make_mut(shape.bounds.as_mut().unwrap());
    let mut marker = bounds.nodes[0].clone();
    marker.flags = blackbox_collision::bounds_flags::INTERNAL;
    marker.name_hash = 0x28b0_bb8d;
    marker.position = [0.1, 0.4, -0.2];
    let mut part = bounds.nodes[0].clone();
    part.child_count = 1;
    part.first_child = 2;
    bounds.nodes[0].child_count = 1;
    bounds.nodes[0].first_child = 1;
    bounds.nodes.extend([part, marker]);
    let spec = shape.dynamics.as_ref().unwrap();
    let pose = (Vec3::ZERO, Quat::IDENTITY);
    let body = PropBody::new(placed.spawner.as_ref().unwrap(), bounds, spec, Mat4::IDENTITY).unwrap();
    assert_eq!(body.rigid.cog(), Vec3::ZERO);
    let child = PropBody::fragment(bounds, 1, spec, pose, Mat4::IDENTITY).unwrap();
    assert_eq!(child.rigid.cog(), Vec3::new(0.1, 0.4, -0.2));
    assert_eq!(child.rigid.inertia(), body.rigid.inertia());
}

#[test]
fn the_sweep_can_put_a_car_before_or_after_two_loose_pieces() {
    use pairs::Pair;
    let mut placed = [placement(1, Vec3::Z * 0.25, 100.0, false, 0.0), placement(2, Vec3::ZERO, 100.0, false, 0.0)];
    let mut world = PropWorld::default();
    world.add_tile(0, &mut placed);
    let [a, b] = placed.map(|p| p.prop_id);
    for (z, expected) in [
        (-1.0, [Pair::Vehicle(b), Pair::Vehicle(a), Pair::Props(b, a)]),
        (1.0, [Pair::Props(b, a), Pair::Vehicle(b), Pair::Vehicle(a)]),
    ] {
        world.sweep_x = false;
        world.active_scratch.extend([a, b]);
        let pairs = world.ordered_pairs(Some((Vec3::Z * z, 1.0)), &[a, b]);
        assert_eq!(pairs.iter().map(|p| p.kind).collect::<Vec<_>>(), expected);
        assert!(world.active_scratch.is_empty(), "a second car must not replay loose pairs");
    }
}

#[test]
fn placement_and_fragment_keep_the_trigger_rotation_at_first_contact() {
    // Synthetic signed rotations checked with the single-precision matrix conversion.
    for (q, expected) in [
        ([0.0, 0.6, 0.0, 0.79998], [0, 0x3f19_9811, 0, 0x3f4c_cd89]),
        ([0.96, 0.0, 0.0, 0.27999], [0x3f75_c28f, 0, 0, 0x3e8f_5adb]),
        ([0.0, 0.96, 0.0, 0.27999], [0, 0x3f75_c28f, 0, 0x3e8f_5adb]),
        ([0.0, 0.0, 0.96, 0.27999], [0, 0, 0x3f75_c28f, 0x3e8f_5adb]),
    ] {
        let mut p = placement(1, Vec3::ZERO, 100.0, false, 0.0);
        let spawn = p.spawner.as_mut().unwrap();
        spawn.orientation = q;
        let shape = p.prop.as_ref().unwrap();
        let bounds = shape.bounds.as_ref().unwrap();
        let spec = shape.dynamics.as_ref().unwrap();
        let parent = PropBody::new(spawn, bounds, spec, p.transform).unwrap();
        let pose = (parent.rigid.position, parent.rigid.orientation);
        let part = PropBody::fragment(bounds, 0, spec, pose, p.transform).unwrap();
        for body in [parent, part] {
            assert_eq!(body.rigid.orientation.to_array().map(f32::to_bits), expected);
        }
    }
}

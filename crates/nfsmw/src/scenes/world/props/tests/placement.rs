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
    assert!(!contact::enters_trigger(vehicle.body(), None, &prop.rigid));
    vehicle.body_mut().place(centre + Vec3::X * 0.5, Quat::IDENTITY);
    assert!(contact::enters_trigger(vehicle.body(), None, &prop.rigid));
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
    assert!(!contact::enters_trigger(vehicle.body(), None, &prop.rigid));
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

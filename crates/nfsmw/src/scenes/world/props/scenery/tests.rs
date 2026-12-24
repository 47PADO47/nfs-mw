//! Synthetic and installed breaker verification.

use super::*;
mod census;
mod glass;
mod installed;
mod lifetime;
mod poles;
mod sawhorse;

#[test]
fn traffic_sliding_along_a_prop_needs_normal_speed_to_trigger_it() {
    use crate::scenes::world::drive::walls::Impact;
    use blackbox_vehicle::{Vehicle, VehicleSpec};

    for (normal, triggered) in [(0.25, false), (2.0, true)] {
        let mut placed = super::super::tests::placement(7, Vec3::ZERO, 100.0, false, 0.0);
        let mut world = PropWorld::default();
        world.add_tile(0, std::slice::from_mut(&mut placed));
        let mut car = Vehicle::new(VehicleSpec::example());
        car.body_mut().place(Vec3::NEG_Z * 2.5, glam::Quat::IDENTITY);
        car.body_mut().linear_velocity = Vec3::new(15.0, 0.0, normal);
        let mut impact = Impact::default();
        world.collide_vehicle(&mut car, None, &mut impact);
        assert!(!impact.contacts.is_empty());
        assert_eq!(world.scenery.models[&placed.prop_id].triggered, triggered);
    }
}

#[test]
fn fixture_power_follows_damage_and_restoration() {
    let mut placed = vec![super::super::tests::placement(7, Vec3::Y, 100.0, false, 0.0)];
    let mut world = PropWorld::default();
    world.add_tile(0, &mut placed);
    let id = placed[0].prop_id;
    assert!(world.fixture_powered(id));
    world.scenery.models.get_mut(&id).unwrap().hidden_parts.insert(11);
    assert!(!world.fixture_powered(id));
    world.reset_model(id);
    assert!(world.fixture_powered(id));
    world.colliders.get_mut(&id).unwrap().body.as_mut().unwrap().moved = true;
    assert!(!world.fixture_powered(id));
    world.colliders.get_mut(&id).unwrap().body.as_mut().unwrap().moved = false;
    world.scenery.models.get_mut(&id).unwrap().hidden = true;
    assert!(!world.fixture_powered(id));
}

#[test]
fn offscreen_release_resets_hidden_parts_and_invalidates_fragment_owners() {
    let mut placed = vec![super::super::tests::placement(7, Vec3::Y, 100.0, false, 0.0)];
    let mut world = PropWorld::default();
    world.add_tile(0, &mut placed);
    let id = placed[0].prop_id;
    let model = world.scenery.models.get_mut(&id).unwrap();
    model.hidden = true;
    model.hidden_parts.insert(11);
    let owner = model.owner.clone();
    world.reset_model(id);
    assert_eq!(owner.strong_count(), 0);
    let model = &world.scenery.models[&id];
    assert!(!model.hidden);
    assert!(model.hidden_parts.is_empty());
    world.remove_tile(0);
    assert!(world.scenery.models.is_empty());
    assert!(world.grid.is_empty());
}

#[test]
fn destroying_a_parent_invalidates_its_children() {
    let placement = super::super::tests::placement(1, Vec3::Y, 100.0, false, 0.0);
    let shape = placement.prop.as_ref().unwrap();
    let spec = shape.dynamics.as_ref().unwrap();
    let mut model = SceneryModel::placed(None, shape.bounds.clone().unwrap(), spec);
    let owner = model.owner.clone();
    assert_eq!(owner.strong_count(), 1);
    model.reset();
    assert_eq!(owner.strong_count(), 0);
    assert_eq!(model.owner.strong_count(), 1);
}

#[test]
fn placed_release_can_remove_later_fragment_ids_during_the_same_cleanup_pass() {
    let mut placed = vec![super::super::tests::placement(7, Vec3::Y, 100.0, false, 0.0)];
    let spec = Arc::make_mut(Arc::make_mut(placed[0].prop.as_mut().unwrap()).dynamics.as_mut().unwrap());
    spec.kill_off_screen = 0.005;
    let spec = placed[0].prop.as_ref().unwrap().dynamics.clone().unwrap();
    let mut world = PropWorld::default();
    world.add_tile(0, &mut placed);
    let id = placed[0].prop_id;
    let owner = world.scenery.models[&id].owner.clone();
    let body = world.colliders.get_mut(&id).unwrap().body.as_mut().unwrap();
    body.lifetime.activate(&spec);
    crate::scenes::world::props::lifetime::track_lifetime(&mut world.live_lifetimes, id);
    let fragment = super::super::body::PropBody::fragment(
        placed[0].prop.as_ref().unwrap().bounds.as_ref().unwrap(),
        0,
        &spec,
        (body.rigid.position, body.rigid.orientation),
        body.transform(1.0),
    )
    .unwrap();
    world.insert_fragment_with(fragment, spec, Vec::new(), owner, true).unwrap();
    assert_eq!(world.len(), 2);
    world.update_lifetimes(
        &blackbox_vehicle::FlatGround::new(0.0),
        Mat4::from_translation(Vec3::splat(1000.0)),
        1.0 / 60.0,
    );
    assert_eq!(world.len(), 1);
    assert_eq!(world.fragment_count(), 0);
}

#[test]
fn a_part_that_came_off_leaves_the_reflection_rays_too() {
    use crate::scenes::world::{detail::DetailState, resident, scenery_groups::SceneryGroups, visibility};
    use blackbox_scenery::ModelNode;

    let node = |name_hash, flags, child_count, first_child| ModelNode {
        name_hash,
        model_hash: name_hash,
        flags,
        parent: 0,
        child_count,
        first_child,
    };
    let (whole, sign) = (MeshHandle::from_raw(5), MeshHandle::from_raw(6));
    let hierarchy = ModelHierarchy { name_hash: 1, nodes: vec![node(10, 0, 1, 1), node(11, 0, 0, 0)] };
    let mut placed = vec![super::super::tests::placement(7, Vec3::Y * 20.0, 100.0, false, 0.0)];
    placed[0].lods[0] = Some(whole);
    placed[0].parts = Some(Arc::new(ModelParts {
        hierarchy: Arc::new(hierarchy),
        meshes: BTreeMap::from([(0, whole), (1, sign)]),
        available: BTreeSet::from([0, 1]),
    }));
    let mut world = PropWorld::default();
    world.add_tile(0, &mut placed);
    let id = placed[0].prop_id;
    let lens = crate::viewer::camera::Lens::look_at(Vec3::ZERO, Vec3::Y * 100.0, 60.0, 0.1, 1.6);
    let camera = visibility::Camera {
        view_proj: lens.view_proj(),
        position: lens.position.to_array(),
        forward: lens.forward.to_array(),
        fov_y_radians: lens.fov_y_degrees.to_radians(),
        light_dir: [0.0, 0.0, -1.0],
    };
    let cull = resident::TileCull::build(&placed);
    let collision = blackbox_collision::CollisionWorld::new(None);
    let meshes = |world: &PropWorld| {
        let tile = resident::CullTile { placed: &placed, cull: &cull, collision: &collision };
        let mut out = Vec::new();
        visibility::collect_around(
            std::iter::once(tile),
            &camera,
            &blackbox_scenery::layout::MOST_WANTED.lod,
            world,
            &SceneryGroups::default(),
            (60.0, 0.0),
            &mut DetailState::default(),
            None,
            &mut out,
        );
        out.iter().map(|i| i.mesh).collect::<Vec<_>>()
    };
    assert_eq!(meshes(&world), [whole, sign]);
    world.scenery.models.get_mut(&id).unwrap().hidden_parts.insert(11);
    assert_eq!(meshes(&world), [whole], "the piece that broke off");
    world.scenery.models.get_mut(&id).unwrap().hidden_parts.insert(10);
    assert!(meshes(&world).is_empty(), "nothing is left of it");
}

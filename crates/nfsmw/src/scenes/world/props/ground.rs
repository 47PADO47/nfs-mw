//! Ground support from enabled box corners and installed point clouds.
//! Spec: `docs/specs/ground-contact-response.md`.

use blackbox_collision::{Shape, bounds_flags};
use blackbox_vehicle::{
    Ground,
    rigid_body::{BOX_CORNERS, BodyState, GroundContact},
};
use glam::Vec3;

use super::body::PropBody;
use crate::scenes::world::body_ground::{BodyGround, SETTINGS};

/// Capture the supporting face before any barrier pushes the body sideways.
pub(super) fn prepare(prop: &mut PropBody, world: &blackbox_collision::CollisionWorld) {
    if prop.rigid.spec().no_ground_collisions {
        return;
    }
    let radius = prop.geometry.primitives.iter().map(|p| p.half.length() + p.centre.length()).fold(3.0_f32, f32::max);
    prop.terrain.get_or_insert_default().update(world, prop.rigid.position.to_array(), radius, &SETTINGS, |_| false);
}

/// One body's ground step. `contacts` is the caller's scratch, so a step does not allocate once warm.
pub(super) fn step(
    prop: &mut PropBody,
    ground: &dyn Ground,
    dt: f32,
    contacts: &mut Vec<GroundContact>,
) -> Option<GroundContact> {
    contacts.clear();
    if prop.attached || prop.rigid.state != BodyState::Awake {
        return None;
    }
    let prepared = prop.terrain.as_deref().map(|cache| BodyGround::new(ground, cache));
    let ground = prepared.as_ref().map_or(ground, |g| g as &dyn Ground);
    contacts.extend(points(prop).filter_map(|point| prop.rigid.ground_contact(point, ground, dt)).take(16));
    prop.rigid.resolve_ground(contacts);
    contacts.iter().find(|c| c.impulse_delta_v > 0.0).copied()
}

fn points(prop: &PropBody) -> impl Iterator<Item = Vec3> + '_ {
    let boxes = prop
        .geometry
        .primitives
        .iter()
        .filter(|p| p.shape == Shape::Box && p.collides(bounds_flags::PRIM_VS_GROUND))
        .flat_map(|p| {
            let b = prop.obb(p);
            BOX_CORNERS.map(|corner| b.centre + b.axes * (b.half * corner))
        });
    let clouds = prop
        .geometry
        .ground_meshes
        .iter()
        .filter(|m| m.flags & bounds_flags::DISABLED == 0)
        .flat_map(|m| &m.points)
        .map(|p| prop.rigid.position + prop.rigid.rotation() * p);
    boxes.chain(clouds)
}

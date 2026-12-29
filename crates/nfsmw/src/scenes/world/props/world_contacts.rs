//! Authored barrier volumes against loose props; `docs/specs/prop-world-barriers.md`.

use blackbox_collision::{BARRIER_TWO_SIDED, CollisionWorld, RayOptions, Shape, WorldBarrier};
use blackbox_vehicle::rigid_body::{ContactParams, PlaneContact};
use glam::Vec3;
use nfsmw_data::{car::physics::SurfaceTable, world::PropDynamics};

use super::body::PropBody;
use crate::audio::{CarContact, ContactSource};
use crate::scenes::world::object_geometry::{BodyGeometryFrame, visit_world_contacts};
#[cfg(test)]
use blackbox_collision::bounds_flags;

pub(super) fn step(
    prop: &mut PropBody,
    spec: &PropDynamics,
    collision: &CollisionWorld,
    surfaces: &SurfaceTable,
    scratch: &mut Vec<WorldBarrier>,
    sounds: &mut Vec<CarContact>,
    visuals: &mut Vec<super::super::impact_effects::RawContact>,
) {
    if !prop.moved
        || spec.no_world_collisions
        || !prop.lifetime.check_world(prop.rigid.linear_velocity.length_squared(), prop.object_contact)
    {
        return;
    }
    let radius = prop.geometry.primitives.iter().fold(3.0_f32, |r, p| r.max(p.half.length() + p.centre.length()));
    // Original smackables use mask zero; scenery membership is an independent query gate.
    let options = RayOptions { exclude: 0, skip_groups: true, ..RayOptions::default() };
    collision.barriers_near_into(prop.rigid.position.to_array(), radius, &options, scratch);
    let frame = BodyGeometryFrame { geometry: &prop.geometry, previous: prop.previous };
    visit_world_contacts(
        frame,
        (prop.rigid.position, prop.rigid.orientation),
        collision,
        scratch,
        |barrier, shape, normal| {
            (shape != Shape::Sphere && barrier.barrier.flags & BARRIER_TWO_SIDED != 0)
                || Vec3::from_array(barrier.normal).dot(normal) > 0.0
        },
        |hit, barrier| {
            let surface = barrier.map_or(0, |b| b.surface_hash);
            let displacement = hit.normal * hit.overlap;
            let point = hit.point + if barrier.is_some() && hit.point_on_first { displacement } else { Vec3::ZERO };
            prop.rigid.position += displacement;
            let walls = &spec.walls;
            let friction = surfaces.world_friction(surface);
            let plane = PlaneContact {
                point,
                normal: hit.normal,
                friction_static: walls.friction[0] * friction,
                friction_kinetic: walls.friction[1].min(walls.friction[0]) * friction,
            };
            let elasticity = (prop.rigid.rotation().transpose() * hit.normal) * walls.elasticity;
            let velocity = prop.rigid.point_velocity(point);
            let reaction = prop.rigid.react_plane(
                &plane,
                &ContactParams { restitution: elasticity.length(), inertia_scale: walls.moment_scale },
            );
            if let Some(reaction) = reaction {
                visuals.push(super::super::impact_effects::RawContact::new(
                    super::super::impact_effects::Kind::World,
                    surface,
                    point,
                    hit.normal,
                    velocity,
                    reaction.impulse / prop.rigid.mass(),
                    prop.rigid.linear_velocity,
                ));
                if spec.sound_profile == 0 {
                    return;
                }
                sounds.push(CarContact {
                    body_pair: None,
                    sound_profile: spec.sound_profile,
                    vehicle: None,
                    audio_zone: Some(nfsmw_data::sound::CollisionZone::from_local_normal(
                        prop.rigid.rotation().transpose() * hit.normal,
                    )),
                    detached: false,
                    source: ContactSource::World,
                    identity: 0,
                    surface,
                    point,
                    normal: hit.normal,
                    velocity,
                    delta_v: reaction.impulse / prop.rigid.mass(),
                    front: false,
                    bottom: false,
                });
            }
        },
    );
}

#[cfg(test)]
mod installed_tests;
#[cfg(test)]
mod tests;

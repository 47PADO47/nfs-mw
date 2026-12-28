//! The barriers against a car's own collision shapes, as the original tests them (`docs/specs/vehicle-rigid-body.md` §4.3).
//! Each shape is a box or a sphere that moved over the step. A contact pushes the body out and is answered at once, so the
//! next barrier and the next shape see the corrected body.

use blackbox_collision::{BARRIER_TWO_SIDED, CollisionWorld, RayOptions, Shape, WorldBarrier, bounds_flags};
use blackbox_vehicle::Vehicle;
use blackbox_vehicle::rigid_body::BodyState;
use glam::Vec3;
use nfsmw_data::car::physics::WallSpec;

use super::{ContactPoint, HitInfo, Impact, MAX_VISUAL_CONTACTS, WallContact, is_front, react, sound, visual};
use crate::scenes::world::object_geometry::{BodyGeometryFrame, ObjectGeometry, barrier_shape, primitive_at};

/// Barriers this near the body's centre are tested at least, metres.
const MIN_REACH: f32 = 3.0;

/// The body's shapes, the barriers of the world and the driver's exclusion mask.
#[derive(Clone, Copy)]
pub struct BodyVolumes<'a> {
    pub frame: BodyGeometryFrame<'a>,
    pub collision: &'a CollisionWorld,
    pub exclusion: u16,
}

impl BodyVolumes<'_> {
    fn barriers(&self, centre: Vec3) -> Vec<WorldBarrier> {
        let shapes = self.frame.geometry.primitives.iter();
        let reach = shapes.fold(MIN_REACH, |r, p| r.max(p.half.length() + p.centre.length()));
        let options = RayOptions { exclude: u32::from(self.exclusion), ..RayOptions::default() };
        let mut barriers = Vec::new();
        self.collision.barriers_near_into(centre.to_array(), reach, &options, &mut barriers);
        // The query lifts a switched-on group's baked exclusion bits for every caller; a driver's mask keeps them.
        barriers.retain(|b| b.group == 0 || u16::from(b.barrier.flags) & self.exclusion == 0);
        barriers
    }

    /// Whether `barrier` stops a shape that it pushes along `normal`. A sphere only ever meets the front.
    fn stops(&self, barrier: &WorldBarrier, shape: Shape, normal: Vec3) -> bool {
        let two_sided = barrier.barrier.flags & BARRIER_TWO_SIDED != 0 || self.collision.group_two_sided(barrier.group);
        (two_sided && shape != Shape::Sphere) || Vec3::from_array(barrier.normal).dot(normal) > 0.0
    }
}

/// Pushes `vehicle` out of the barriers its shapes are in, answers each contact and reports all of it in `impact`.
pub fn resolve_volumes(
    vehicle: &mut Vehicle,
    volumes: &BodyVolumes<'_>,
    walls: &WallSpec,
    world_friction: &dyn Fn(u32) -> f32,
    head_on_damping: bool,
    impact: &mut Impact,
) {
    if vehicle.body().state != BodyState::Awake {
        return;
    }
    let barriers = volumes.barriers(vehicle.body().position);
    if barriers.is_empty() {
        return;
    }
    let mut deepest = 0.0;
    let mut strongest = 0.0_f32;
    for primitive in &volumes.frame.geometry.primitives {
        if !primitive.collides(bounds_flags::PRIM_VS_WORLD) {
            continue;
        }
        let bounds = primitive_at(primitive, (vehicle.body().position, vehicle.body().orientation));
        let travel = bounds.centre - primitive_at(primitive, volumes.frame.previous).centre;
        let mut shape = ObjectGeometry { bounds, shape: primitive.shape, travel, surface: primitive.surface };
        for barrier in &barriers {
            let Some(hit) = shape.contact(&barrier_shape(barrier)) else { continue };
            if !volumes.stops(barrier, primitive.shape, hit.normal) {
                continue;
            }
            let push = hit.normal * hit.overlap;
            let contact = WallContact {
                point: if hit.point_on_first { hit.point + push } else { hit.point },
                normal: hit.normal,
                depth: hit.overlap,
                prop: None,
                info: Some(HitInfo {
                    barrier: true,
                    surface: barrier.surface_hash,
                    section: barrier.section,
                    instance: barrier.instance,
                }),
            };
            vehicle.body_mut().position += push;
            shape.bounds.centre += push;

            impact.rigid += 1;
            impact.contacts.push(ContactPoint::from(&contact));
            if hit.overlap > deepest {
                deepest = hit.overlap;
                impact.deepest = Some((contact.point, contact.info));
                impact.front = is_front(vehicle.body().rotation(), contact.normal);
            }
            let (mut seen, heard) = (visual(vehicle.body(), &contact), sound(vehicle.body(), &contact));
            let delta_v = react(vehicle, &contact, walls, world_friction, head_on_damping, impact);
            if let Some(delta_v) = delta_v {
                strongest = strongest.max(delta_v);
                seen.impulse_delta_v = delta_v;
                impact.sounds.push(crate::audio::CarContact { delta_v, ..heard });
            }
            if impact.visuals.len() < MAX_VISUAL_CONTACTS {
                impact.visuals.push(seen);
            }
        }
    }
    if strongest > 0.0 {
        vehicle.notify_collision(strongest);
    }
}

#[cfg(test)]
mod tests;

//! Collision shapes in the current and previous fixed-tick body frames.

use blackbox_collision::{BodyGeometry, BodyPrimitive, Shape, WorldBarrier, bounds_flags};
use blackbox_vehicle::rigid_body::{
    Obb, ObbContact, RigidBody, Sphere, box_contact, sphere_box_contact, sphere_contact,
};
use glam::{Mat3, Quat, Vec3};

pub type BodyPose = (Vec3, Quat);

#[derive(Clone, Copy)]
pub struct BodyGeometryFrame<'a> {
    pub geometry: &'a BodyGeometry,
    pub previous: BodyPose,
}

pub struct ObjectGeometry {
    pub bounds: Obb,
    pub shape: Shape,
    pub travel: Vec3,
    pub surface: u32,
}

pub fn primitive_at(p: &BodyPrimitive, pose: BodyPose) -> Obb {
    let rotation = Mat3::from_quat(pose.1);
    Obb { centre: pose.0 + rotation * p.centre, axes: Mat3::from_quat(pose.1 * p.rotation), half: p.half }
}

/// A barrier as the volume bodies meet: a box as wide and high as the barrier, without thickness.
pub fn barrier_shape(world: &WorldBarrier) -> ObjectGeometry {
    let barrier = &world.barrier;
    let p0 = Vec3::from_array(barrier.p0);
    let p1 = Vec3::from_array(barrier.p1);
    let forward = Vec3::from_array(world.normal);
    let width = Vec3::new(p1.x - p0.x, 0.0, p1.z - p0.z).length();
    ObjectGeometry {
        bounds: Obb {
            centre: (p0 + p1) * 0.5,
            axes: Mat3::from_cols(Vec3::Y.cross(forward), Vec3::Y, forward),
            half: Vec3::new(width * 0.5, (p1.y - p0.y).abs() * 0.5, 0.0),
        },
        shape: Shape::Box,
        travel: Vec3::ZERO,
        surface: world.surface_hash,
    }
}

/// World collision order is fixed boxes, then barriers. The callback applies each correction
/// and answers the contact before the next pair. See docs/specs/prop-world-barriers.md.
pub(super) fn visit_world_contacts(
    frame: BodyGeometryFrame<'_>,
    (mut centre, orientation): BodyPose,
    world: &blackbox_collision::CollisionWorld,
    barriers: &[WorldBarrier],
    stops: impl Fn(&WorldBarrier, Shape, Vec3) -> bool,
    mut respond: impl FnMut(ObbContact, Option<&WorldBarrier>),
) {
    let primitives = || frame.geometry.primitives.iter().filter(|p| p.collides(bounds_flags::PRIM_VS_WORLD));
    for fixed in world.grid().into_iter().flat_map(|grid| &grid.track_boxes) {
        let volume = ObjectGeometry {
            bounds: Obb {
                axes: Mat3::from_cols_array_2d(&fixed.axes),
                centre: Vec3::from_array(fixed.centre),
                half: Vec3::from_array(fixed.half),
            },
            shape: Shape::Box,
            travel: Vec3::ZERO,
            surface: 0,
        };
        for primitive in primitives() {
            let reach = primitive.centre.length() + primitive.half.length() + volume.bounds.half.length();
            if centre.distance_squared(volume.bounds.centre) > reach * reach {
                continue;
            }
            let shape = moving_shape(primitive, (centre, orientation), frame.previous);
            let Some(hit) = shape.contact(&volume) else { continue };
            centre += hit.normal * hit.overlap;
            respond(hit, None);
        }
    }
    if barriers.is_empty() {
        return;
    }
    for primitive in primitives() {
        let mut shape = moving_shape(primitive, (centre, orientation), frame.previous);
        for barrier in barriers {
            let Some(hit) = shape.contact(&barrier_shape(barrier)) else { continue };
            if !stops(barrier, primitive.shape, hit.normal) {
                continue;
            }
            let push = hit.normal * hit.overlap;
            centre += push;
            shape.bounds.centre += push;
            // Keep the original sweep start for the next barrier's face selection.
            shape.travel += push;
            respond(hit, Some(barrier));
        }
    }
}

fn moving_shape(primitive: &BodyPrimitive, pose: BodyPose, previous: BodyPose) -> ObjectGeometry {
    let bounds = primitive_at(primitive, pose);
    ObjectGeometry {
        travel: bounds.centre - primitive_at(primitive, previous).centre,
        bounds,
        shape: primitive.shape,
        surface: primitive.surface,
    }
}

#[cfg(test)]
pub fn object_shapes(body: &RigidBody, frame: Option<BodyGeometryFrame<'_>>) -> Vec<ObjectGeometry> {
    let Some(frame) = frame else {
        return vec![ObjectGeometry {
            bounds: Obb { centre: body.position, axes: body.rotation(), half: body.dimension() },
            shape: Shape::Box,
            travel: Vec3::ZERO,
            surface: 0,
        }];
    };
    frame
        .geometry
        .primitives
        .iter()
        .filter(|p| p.collides(bounds_flags::PRIM_VS_OBJECTS))
        .map(|p| {
            let bounds = primitive_at(p, (body.position, body.orientation));
            let previous = frame.previous.0 + Mat3::from_quat(frame.previous.1) * p.centre;
            ObjectGeometry { travel: bounds.centre - previous, bounds, shape: p.shape, surface: p.surface }
        })
        .collect()
}

/// Original runtime order, including slots that the channel/disabled filter may skip.
pub fn object_shape_count(frame: Option<BodyGeometryFrame<'_>>) -> usize {
    frame.map_or(1, |frame| frame.geometry.primitives.len())
}

/// Prepare one shape from the current body pose while retaining its fixed-tick previous centre.
pub fn object_shape_at(body: &RigidBody, frame: Option<BodyGeometryFrame<'_>>, index: usize) -> Option<ObjectGeometry> {
    let Some(frame) = frame else {
        return (index == 0).then(|| ObjectGeometry {
            bounds: Obb { centre: body.position, axes: body.rotation(), half: body.dimension() },
            shape: Shape::Box,
            travel: Vec3::ZERO,
            surface: 0,
        });
    };
    let primitive = frame.geometry.primitives.get(index)?;
    if !primitive.collides(bounds_flags::PRIM_VS_OBJECTS) {
        return None;
    }
    let bounds = primitive_at(primitive, (body.position, body.orientation));
    let previous = frame.previous.0 + Mat3::from_quat(frame.previous.1) * primitive.centre;
    Some(ObjectGeometry {
        travel: bounds.centre - previous,
        bounds,
        shape: primitive.shape,
        surface: primitive.surface,
    })
}

#[cfg(test)]
mod tests;

impl ObjectGeometry {
    fn sphere(&self) -> Sphere {
        Sphere { centre: self.bounds.centre, radius: self.bounds.half.x }
    }

    pub fn contact(&self, other: &Self) -> Option<ObbContact> {
        match (self.shape, other.shape) {
            (Shape::Box, Shape::Box) => box_contact(&self.bounds, &other.bounds, self.travel, other.travel),
            (Shape::Sphere, Shape::Sphere) => sphere_contact(self.sphere(), other.sphere()),
            (Shape::Sphere, Shape::Box) => sphere_box_contact(self.sphere(), &other.bounds, self.travel - other.travel),
            (Shape::Box, Shape::Sphere) => {
                let hit = sphere_box_contact(other.sphere(), &self.bounds, other.travel - self.travel)?;
                Some(ObbContact { normal: -hit.normal, point_on_first: !hit.point_on_first, ..hit })
            }
            _ => None,
        }
    }
}

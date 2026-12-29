//! Original contact materials, attachment and no-car-effect overrides.

use blackbox_collision::{Shape, bounds_flags};
use blackbox_vehicle::rigid_body::{
    BodyContact, BodyHit, BodyReaction, Obb, ObbContact, RigidBody, Separation, box_contact, resolve_bodies,
};
use glam::{Mat3, Vec3};
use nfsmw_data::world::PropDynamics;

use crate::scenes::world::object_geometry::{BodyGeometryFrame, ObjectGeometry, primitive_at};

/// Placement triggers predict translation before the vehicle integrates or resolves other pairs.
#[derive(Clone, Copy)]
pub struct VehicleSweep<'a> {
    pub frame: BodyGeometryFrame<'a>,
    pub travel: Vec3,
}

pub(super) fn vehicle_bounds(car: &RigidBody, sweep: Option<VehicleSweep<'_>>) -> blackbox_scene::Aabb {
    let centre = super::space::to_render(car.position.to_array());
    let Some(s) = sweep else {
        return blackbox_scene::Aabb::new(centre - car.radius(), centre + car.radius());
    };
    let radius =
        s.frame.geometry.primitives.iter().map(|p| p.centre.length() + p.half.length()).fold(car.radius(), f32::max);
    let previous = super::space::to_render(s.frame.previous.0.to_array());
    let predicted = super::space::to_render((s.frame.previous.0 + s.travel).to_array());
    blackbox_scene::Aabb::new(
        centre.min(previous).min(predicted) - radius,
        centre.max(previous).max(predicted) + radius,
    )
}

pub(super) fn shape_count(frame: Option<BodyGeometryFrame<'_>>) -> usize {
    frame.map_or(1, |f| f.geometry.primitives.iter().filter(|p| p.collides(bounds_flags::PRIM_VS_OBJECTS)).count())
}

/// Broad phase includes the trigger, even when the first physical shape lies in a different cell.
pub(super) fn include_trigger(bounds: &mut blackbox_scene::Aabb, prop: &super::PropBody) {
    if prop.moved {
        return;
    }
    let b = trigger_box(prop);
    let extent = b.axes.x_axis.abs() * b.half.x + b.axes.y_axis * b.half.y + b.axes.z_axis.abs() * b.half.z;
    bounds.extend(super::space::to_render((b.centre - extent).to_array()));
    bounds.extend(super::space::to_render((b.centre + extent).to_array()));
}

fn trigger_box(prop: &super::PropBody) -> Obb {
    let mut axes = prop.rigid.rotation();
    axes.y_axis = Vec3::Y;
    Obb { centre: prop.rigid.position, axes, half: prop.trigger_half }
}

/// A placed model's activation box has world up, even on a tipped object. Its physical box keeps
/// all three rotated axes once activated. See docs/specs/prop-attributes.md.
pub(super) fn enters_trigger(car: &RigidBody, sweep: Option<super::VehicleSweep<'_>>, prop: &super::PropBody) -> bool {
    let (centre, axes, travel) = match sweep {
        Some(s) => (s.frame.previous.0 + s.travel, Mat3::from_quat(s.frame.previous.1), s.travel),
        None => (car.position, car.rotation(), Vec3::ZERO),
    };
    let delta = centre - prop.rigid.position;
    let radius = car.radius() + prop.rigid.radius() + travel.length();
    if delta.x * delta.x + delta.z * delta.z > radius * radius {
        return false;
    }
    let vehicle = Obb { centre, axes, half: car.dimension() };
    let trigger = trigger_box(prop);
    box_contact(&vehicle, &trigger, travel, Vec3::ZERO).is_some()
}

impl super::PropWorld {
    /// Entering an activation box starts simulation. A later impact tests just the physical primitives,
    /// even if the car has already left the box (see the placed trigger in prop-attributes.md).
    pub(super) fn activate_for_vehicle(
        &mut self,
        id: u32,
        car: &RigidBody,
        sweep: Option<super::VehicleSweep<'_>>,
    ) -> Option<&super::PropBody> {
        let c = self.colliders.get_mut(&id)?;
        let prop = c.body.as_mut()?;
        let spec = c.shape.dynamics.as_ref()?;
        if prop.moved || prop.lifetime.active || spec.no_trigger {
            return Some(prop);
        }
        if !enters_trigger(car, sweep, prop) {
            return None;
        }
        prop.lifetime.activate(spec);
        super::lifetime::track_lifetime(&mut self.live_lifetimes, id);
        Some(prop)
    }
}

/// Prepare only the primitive being visited, retaining its fixed-tick previous centre.
pub(super) fn shape(body: &RigidBody, frame: Option<BodyGeometryFrame<'_>>, index: usize) -> Option<ObjectGeometry> {
    let Some(frame) = frame else {
        return (index == 0).then(|| ObjectGeometry {
            bounds: blackbox_vehicle::rigid_body::Obb {
                centre: body.position,
                axes: body.rotation(),
                half: body.dimension(),
            },
            shape: Shape::Box,
            travel: Vec3::ZERO,
            surface: 0,
        });
    };
    let primitive =
        frame.geometry.primitives.iter().filter(|p| p.collides(bounds_flags::PRIM_VS_OBJECTS)).nth(index)?;
    let bounds = primitive_at(primitive, (body.position, body.orientation));
    let previous = primitive_at(primitive, frame.previous).centre;
    Some(ObjectGeometry {
        travel: bounds.centre - previous,
        bounds,
        shape: primitive.shape,
        surface: primitive.surface,
    })
}

pub(super) fn parameters(
    body: &RigidBody,
    normal: Vec3,
    spec: &PropDynamics,
    attached: bool,
    partner_immobile: bool,
) -> BodyHit {
    let mut hit = material(body, normal);
    hit.immobile = spec.immobile || attached;
    if !partner_immobile && !spec.immobile && attached {
        hit.breaking_impulse = spec.detach_impulse.max(0.0);
    }
    hit
}

pub(super) fn material(body: &RigidBody, normal: Vec3) -> BodyHit {
    let m = body.spec().objects;
    BodyHit {
        restitution: m.restitution(body.rotation().transpose() * normal),
        inertia_scale: m.inertia_scale,
        mass_scale: m.mass_scale,
        ..BodyHit::default()
    }
}

/// Returns impulse and each body's post-contact immobility. Contact flags do not freeze a moving car.
pub(super) fn resolve(
    a: &mut RigidBody,
    b: &mut RigidBody,
    c: ObbContact,
    ha: BodyHit,
    hb: BodyHit,
    separation: Separation,
) -> Option<BodyReaction> {
    let contact = BodyContact::from_geometry(c, a.spec().objects.friction_with(&b.spec().objects));
    resolve_bodies(a, b, &contact, &ha, &hb, separation)
}

//! Walls and barriers against the car's body (`docs/specs/vehicle-rigid-body.md` §4.3, with the data
//! in `docs/formats/collision.md`).
//!
//! The vehicle library resolves the road under the tyres and the body box against the ground. Walls
//! are the game's job: probes on the body's mid-height outline are cast from its centre against the
//! resident collision packs (barriers and steep faces), and every one that sticks into something is
//! pushed out and reacts through the rigid body's impulse routine with the car's wall friction and
//! restitution.
//!
//! A car whose own collision shapes are known meets the barriers with those instead, as the original does (`volumes.rs`);
//! the outline probes remain for bikes and for bodies without shapes.

use blackbox_collision::{BARRIER_TWO_SIDED, CollisionWorld, HitKind, RayOptions};
use blackbox_vehicle::Vehicle;
use blackbox_vehicle::rigid_body::{ContactParams, PlaneContact};
use glam::{Mat3, Vec3};
use nfsmw_data::car::physics::WallSpec;
use nfsmw_data::world::PropKind;

use crate::audio::CarContact;
use crate::scenes::world::events::{DamageHit, OtherBody};
use crate::scenes::world::props::{Obb, PropWorld};
use crate::scenes::world::space;

/// Shallow faces belong to ground handling, including origin-facing downward normals.
const FLOOR_NORMAL: f32 = 0.7;
/// Hits deeper than this are ignored (a wall we are already far inside is not one we just hit).
const MAX_DEPTH: f32 = 1.5;
/// The most a wall pushes a body out of itself in one step (m): a bike at 90 m/s moves 1.5 m in a step (the sweep puts a centre that crossed a thin wall back by that much), and a push of more than that is a
/// contact that found the body deep inside something, which must not throw it across the road.
const MAX_PUSH: f32 = 2.0;
/// Visual telemetry budget, deepest first; the physics contacts remain unrestricted.
const MAX_VISUAL_CONTACTS: usize = 16;

/// Where a wall contact came from in the collision data, for the log.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitInfo {
    pub barrier: bool,
    /// The `simsurface` hash.
    pub surface: u32,
    pub section: u32,
    pub instance: usize,
}

/// What a wall contact is, for drawing it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactKind {
    /// A barrier of the collision packs (guard rails, concrete barriers, fences).
    Barrier,
    /// A steep face of the packs.
    Face,
    /// A rigid prop.
    PropRigid,
    /// A movable prop; its mass comes from the installed attributes.
    PropMovable,
}

/// Where the car met something this step, as the debug view draws it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContactPoint {
    pub point: Vec3,
    pub normal: Vec3,
    pub kind: ContactKind,
}

/// Inputs for collision visuals, captured before the wall response (physics space).
/// Selection and emission are specified in `docs/specs/vehicle-visual-effects.md`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VisualContact {
    pub point: Vec3,
    pub normal: Vec3,
    /// Velocity of this body point, including rotation, before any wall/prop response.
    pub velocity: Vec3,
    /// This contact's actual normal impulse divided by car mass, m/s; zero without a reaction.
    pub impulse_delta_v: f32,
    /// World material hash, including 0; prop materials have not yet been retained by the host.
    pub surface: Option<u32>,
    pub kind: ContactKind,
    pub info: Option<HitInfo>,
    pub prop: Option<u32>,
}

/// A probe point sticking into a wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallContact {
    /// Where the wall is, world space.
    pub point: Vec3,
    /// Unit normal facing the car.
    pub normal: Vec3,
    /// How far the probe is past the wall, metres.
    pub depth: f32,
    /// The prop this is, if it is one (its id, and its mass when it is a light one).
    pub prop: Option<(u32, Option<f32>)>,
    /// The collision data it is, unless it is a prop.
    pub info: Option<HitInfo>,
}

/// The probe points on the body's outline at mid-height, in the body frame: the four corners and the
/// middle of each side.
fn probes(half: Vec3) -> [Vec3; 8] {
    [
        Vec3::new(half.x, 0.0, half.z),
        Vec3::new(-half.x, 0.0, half.z),
        Vec3::new(half.x, 0.0, -half.z),
        Vec3::new(-half.x, 0.0, -half.z),
        Vec3::new(0.0, 0.0, half.z),
        Vec3::new(0.0, 0.0, -half.z),
        Vec3::new(half.x, 0.0, 0.0),
        Vec3::new(-half.x, 0.0, 0.0),
    ]
}

/// What a segment meets: where, the surface normal facing the segment's start, and the prop it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub point: Vec3,
    pub normal: Vec3,
    pub prop: Option<(u32, Option<f32>)>,
    pub info: Option<HitInfo>,
}

pub type Cast<'a> = &'a dyn Fn(Vec3, Vec3) -> Option<Hit>;

/// Ray casts against the resident collision packs: faces and barriers.
///
/// The caller supplies the body's driver mask; scenery groups are independently inactive in free roam. The mask also
/// covers the walls of a group that is in the world: traffic and police drive through a race's walls and the career's
/// gates, which stop the player and the racers only (`docs/specs/race-barriers.md` section 6).
/// A barrier is a wall from its front side only unless it is marked two-sided, or its scenery group is (a race's walls,
/// [`CollisionWorld::set_group_two_sided`]); a ray that reaches it from behind passes (`docs/formats/collision.md`,
/// "Query semantics" 6).
pub fn world_cast_with_mask(collision: &CollisionWorld, exclusion: u16) -> impl Fn(Vec3, Vec3) -> Option<Hit> + '_ {
    let options = RayOptions { exclude: u32::from(exclusion), skip_groups: true, ..RayOptions::default() };
    move |from, to| {
        let accept = |hit: &blackbox_collision::Hit| eligible(hit, collision, exclusion);
        let hit = collision.ray_cast_filtered(from.to_array(), to.to_array(), &options, accept)?;
        let info = HitInfo {
            barrier: hit.kind == HitKind::Barrier,
            surface: hit.surface_hash,
            section: hit.section,
            instance: hit.instance,
        };
        Some(Hit { point: Vec3::from(hit.point), normal: Vec3::from(hit.normal), prop: None, info: Some(info) })
    }
}

/// Reject floors, rear-facing one-way barriers and the group walls the driver's mask excludes before they can hide a
/// valid wall farther along the probe. A ray normal faces its origin, so a floor can have either sign of y.
fn eligible(hit: &blackbox_collision::Hit, collision: &CollisionWorld, exclusion: u16) -> bool {
    if hit.kind == HitKind::Face && hit.normal[1].abs() > FLOOR_NORMAL {
        return false;
    }
    if hit.kind != HitKind::Barrier {
        return true;
    }
    // The query lifts a switched-on group's baked exclusion bits for every caller; a driver's mask keeps them.
    if hit.group != 0 && u16::from(hit.surface_flags) & exclusion != 0 {
        return false;
    }
    let two_sided = hit.surface_flags & BARRIER_TWO_SIDED != 0 || collision.group_two_sided(hit.group);
    two_sided || hit.front_facing
}

/// The props the body's box overlaps, as wall contacts (physics space): the world's props are found by
/// box overlap, not by probe lines, so a thin post or a cone between two probes is not missed.
pub type PropQuery<'a> = &'a dyn Fn(Vec3, Mat3, Vec3) -> Vec<WallContact>;

pub fn world_props(props: &PropWorld) -> impl Fn(Vec3, Mat3, Vec3) -> Vec<WallContact> + '_ {
    move |centre, rot, half| {
        // Physics axes to render axes: the same map as for points.
        let to_render = |v: Vec3| space::to_render(v.to_array());
        let car = Obb { centre: to_render(centre), axes: [rot.x_axis, rot.y_axis, rot.z_axis].map(to_render), half };
        props
            .overlaps(&car)
            .into_iter()
            .map(|o| {
                let normal = Vec3::from(space::to_physics(o.normal));
                let mass = match o.kind {
                    PropKind::Movable { mass } => Some(mass),
                    PropKind::Rigid => None,
                };
                // Where the car's box touches: its extreme point towards the prop.
                let reach =
                    (0..3).map(|i| half[i] * [rot.x_axis, rot.y_axis, rot.z_axis][i].dot(normal).abs()).sum::<f32>();
                WallContact {
                    point: centre - normal * reach,
                    normal,
                    depth: o.depth,
                    prop: Some((o.id, mass)),
                    info: None,
                }
            })
            .collect()
    }
}

/// The probes of a body at `position` with orientation `rot` and half extents `half` that are in a
/// wall, deepest first. Only barriers, props and steep faces count; the ground is the tyres' business.
#[cfg(test)]
pub fn find(cast: Cast<'_>, props: PropQuery<'_>, position: Vec3, rot: Mat3, half: Vec3) -> Vec<WallContact> {
    let mut found = Vec::new();
    find_into(cast, props, (position, position), rot, half, &mut found);
    found
}

/// As `find`, but fills `found` (cleared first) so the caller's buffer is reused from step to step. The body moved
/// from `previous` to `position` (`moved`) this step: a wall its centre crossed is a contact too (`sweep.rs`).
pub fn find_into(
    cast: Cast<'_>,
    props: PropQuery<'_>,
    (previous, position): (Vec3, Vec3),
    rot: Mat3,
    half: Vec3,
    found: &mut Vec<WallContact>,
) {
    found.clear();
    if let Some(swept) = sweep::sweep_contact(cast, previous, position) {
        // The centre is past a wall: probes cast from it would push the car on through. It goes back first.
        found.push(swept);
        return;
    }
    found.extend(probes(half).iter().filter_map(|&local| {
        let probe = position + rot * local;
        let hit = cast(position, probe)?;
        if hit.normal.y.abs() > FLOOR_NORMAL && hit.prop.is_none() {
            return None;
        }
        let depth = (hit.point - probe).dot(hit.normal);
        if depth >= MAX_DEPTH {
            log::debug!("ignored, too deep ({depth:.2} m): prop {:?} info {:?}", hit.prop, hit.info);
        }
        (depth > 1e-4 && depth < MAX_DEPTH).then_some(WallContact {
            point: hit.point,
            normal: hit.normal,
            depth,
            prop: hit.prop,
            info: hit.info,
        })
    }));
    for c in props(position, rot, half) {
        if c.depth >= MAX_DEPTH {
            log::debug!("ignored, too deep ({:.2} m): prop {:?}", c.depth, c.prop);
            continue;
        }
        found.push(c);
    }
    found.sort_by(|a, b| b.depth.total_cmp(&a.depth));
}

/// What a step against the world did.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Impact {
    pub effects: Vec<crate::scenes::world::impact_effects::RawContact>,
    /// Unbounded contact metadata for sound, independent of the visual telemetry budget.
    pub sounds: Vec<CarContact>,
    /// Damage callback data captured before each successful response.
    pub damage: Vec<DamageHit>,
    /// At least one non-ground response passed both drag wreck speed tests.
    pub drag_crash: bool,
    /// The strongest wall impulse, N s (0 without a hit).
    pub impulse: f32,
    /// Light props the car ran into, with their masses: the caller knocks them over.
    pub knocked: Vec<(u32, f32)>,
    /// How many rigid contacts the car has with the world this step (touching, not only hitting).
    pub rigid: usize,
    /// The deepest contact is on the car's front or back rather than its side.
    pub front: bool,
    /// Where the deepest contact is (physics space) and what it is.
    pub deepest: Option<(Vec3, Option<HitInfo>)>,
    /// Every contact of the step (physics space), deepest first: what `debug collisions` draws.
    pub contacts: Vec<ContactPoint>,
    /// At most sixteen rigid contacts, deepest first, retaining their pre-response velocities.
    pub visuals: Vec<VisualContact>,
    /// The props the car hit this step with their `COST_TO_STATE` (prop id, cost): what the free-roam 911 logic sums.
    pub smacked: Vec<(u32, u32)>,
}

impl From<&WallContact> for ContactPoint {
    fn from(c: &WallContact) -> Self {
        let kind = match (c.prop, c.info) {
            (Some((_, Some(_))), _) => ContactKind::PropMovable,
            (Some((_, None)), _) => ContactKind::PropRigid,
            (None, Some(HitInfo { barrier: true, .. })) => ContactKind::Barrier,
            (None, _) => ContactKind::Face,
        };
        Self { point: c.point, normal: c.normal, kind }
    }
}

fn is_light(c: &WallContact) -> bool {
    matches!(c.prop, Some((_, Some(_))))
}

/// What the car does about a contact, for the log.
fn action(c: &WallContact) -> &'static str {
    match ContactPoint::from(c).kind {
        ContactKind::PropMovable => "knocked over (prop hidden for a while, car loses momentum)",
        ContactKind::PropRigid => "wall response (prop stays)",
        ContactKind::Barrier => "wall response (barrier)",
        ContactKind::Face => "wall response (steep face)",
    }
}

/// Resolve contacts on `vehicle`. Rigid contacts react with the wall friction and restitution and the
/// deepest pushes the body out; a light prop only costs the car the momentum it takes to push it away.
#[cfg(test)]
pub fn resolve(vehicle: &mut Vehicle, cast: Cast<'_>, props: PropQuery<'_>, walls: &WallSpec) -> Impact {
    let previous = vehicle.body().position;
    resolve_into(vehicle, previous, cast, props, walls, &|_| 1.0, true, &mut Vec::new())
}

/// As `resolve`, with the contact list built in `scratch` (cleared first) so a caller that keeps the buffer does not
/// allocate per step. `previous` is where the body's centre was at the start of the step: a wall it crossed since
/// pushes it back.
#[allow(clippy::too_many_arguments)]
pub fn resolve_into(
    vehicle: &mut Vehicle,
    previous: Vec3,
    cast: Cast<'_>,
    props: PropQuery<'_>,
    walls: &WallSpec,
    world_friction: &dyn Fn(u32) -> f32,
    head_on_damping: bool,
    scratch: &mut Vec<WallContact>,
) -> Impact {
    let body = vehicle.body();
    let half = body.dimension() + body.spec().collision_box_pad;
    let (position, rot, car_mass) = (body.position, body.rotation(), body.mass());
    find_into(cast, props, (previous, position), rot, half, scratch);
    let contacts = scratch.as_slice();
    if log::log_enabled!(log::Level::Debug) {
        for c in contacts {
            log::debug!(
                "collision {:?} prop {:?} info {:?} at {:?}: {}",
                ContactPoint::from(c).kind,
                c.prop.map(|(id, _)| id),
                c.info,
                c.point,
                action(c),
            );
        }
    }
    let visuals = contacts.iter().filter(|c| !is_light(c)).take(MAX_VISUAL_CONTACTS).map(|c| visual(body, c)).collect();
    let mut impact =
        Impact { contacts: contacts.iter().map(ContactPoint::from).collect(), visuals, ..Impact::default() };
    impact.sounds = contacts.iter().map(|c| sound(body, c)).collect();

    for c in contacts.iter().filter(|c| is_light(c)) {
        if let Some((id, Some(mass))) = c.prop
            && !impact.knocked.iter().any(|&(k, _)| k == id)
        {
            impact.knocked.push((id, mass));
            // Pushing the prop away takes a share of the momentum: m_car / (m_car + m_prop).
            vehicle.body_mut().linear_velocity *= car_mass / (car_mass + mass);
            if let Some(sound) = impact.sounds.iter_mut().find(|s| s.identity == u64::from(id)) {
                sound.delta_v = sound.closing_speed() * mass / (car_mass + mass);
            }
        }
    }

    let Some(deepest) = contacts.iter().find(|c| !is_light(c)).copied() else {
        impact.sounds.retain(|c| c.delta_v > 0.0);
        return impact;
    };
    impact.rigid = contacts.iter().filter(|c| !is_light(c)).count();
    impact.deepest = Some((deepest.point, deepest.info));
    impact.front = is_front(rot, deepest.normal);
    for (index, c) in contacts.iter().filter(|c| !is_light(c)).enumerate() {
        if let Some(delta_v) = react(vehicle, c, walls, world_friction, head_on_damping, &mut impact) {
            if let Some(visual) = impact.visuals.get_mut(index) {
                visual.impulse_delta_v = delta_v;
            }
            // One reaction per step, as the ground code does: the deepest contact decides.
            break;
        }
    }
    vehicle.body_mut().position += push_out(deepest.normal, deepest.depth);
    if impact.impulse > 0.0 {
        vehicle.notify_collision(impact.impulse / car_mass);
    }
    impact.sounds.retain(|c| c.delta_v > 0.0);
    impact
}

fn is_front(rot: Mat3, normal: Vec3) -> bool {
    normal.dot(rot.z_axis).abs() > normal.dot(rot.x_axis).abs()
}

/// The velocity response of `vehicle` to one rigid contact. Reports it in `impact` and returns the change of speed (m/s);
/// `None` when the body is not moving into the wall.
fn react(
    vehicle: &mut Vehicle,
    c: &WallContact,
    walls: &WallSpec,
    world_friction: &dyn Fn(u32) -> f32,
    head_on_damping: bool,
    impact: &mut Impact,
) -> Option<f32> {
    let (rot, n, mass) = (vehicle.body().rotation(), c.normal, vehicle.body().mass());
    let e = rot.transpose() * n * walls.elasticity;
    let surface = c.info.map_or(1.0, |info| world_friction(info.surface));
    let plane = PlaneContact {
        point: c.point,
        normal: n,
        friction_static: walls.friction[0] * surface,
        friction_kinetic: walls.friction[1].min(walls.friction[0]) * surface,
    };
    let params = ContactParams { restitution: e.length(), inertia_scale: walls.moment_scale };
    let body_velocity = vehicle.body().linear_velocity;
    let closing_velocity = vehicle.body().point_velocity(c.point);
    let damage = DamageHit::capture(vehicle.body(), c.point, n, closing_velocity.length(), OtherBody::default());
    let (centre, params) = vehicle.wall_reaction(n, params, head_on_damping);
    let reaction = vehicle.body_mut().react_plane_at(&plane, &params, Some(centre))?;
    if c.prop.is_none() {
        vehicle.notify_wall_contact(c.point, n, closing_velocity, body_velocity);
    }
    let delta_v = reaction.impulse / mass;
    impact.effects.push(crate::scenes::world::impact_effects::RawContact::new(
        match c.prop {
            Some(_) => crate::scenes::world::impact_effects::Kind::Object,
            None => crate::scenes::world::impact_effects::Kind::World,
        },
        c.info.map_or(0, |i| i.surface),
        c.point,
        n,
        closing_velocity,
        delta_v,
        vehicle.body().linear_velocity,
    ));
    let mut damage = damage.resolved(vehicle.body(), delta_v, false);
    impact.drag_crash |= damage.totals_drag_car(vehicle.body());
    damage.closing_speed = reaction.closing_speed.abs();
    impact.damage.push(damage);
    impact.impulse = impact.impulse.max(reaction.impulse);
    if let Some(sound) = impact.sounds.iter_mut().find(|s| s.point == c.point && s.normal == n) {
        sound.delta_v = delta_v;
    }
    Some(delta_v)
}

/// How a wall of normal `normal` moves a body that is `depth` inside it: out along the normal, by at most [`MAX_PUSH`] (2 m), and never down.
/// A wall that leans over the road (a normal pointing a little down, which the probes accept up to [`FLOOR_NORMAL`]) pushed a bike
/// into the road it stood on, under the reach of its tyres' rays, and it fell through the map (`docs/specs/ride6-feel-round14.md`,
/// section 3); a push along the road's surface cannot do that.
pub(super) fn push_out(normal: Vec3, depth: f32) -> Vec3 {
    let push = normal * depth.min(MAX_PUSH);
    Vec3::new(push.x, push.y.max(0.0), push.z)
}

mod report;
mod sweep;
mod volumes;
use report::{sound, visual};
pub use volumes::{BodyVolumes, resolve_volumes};

#[cfg(test)]
mod push_tests;
#[cfg(test)]
mod regression_tests;
#[cfg(test)]
mod visual_tests;

#[cfg(test)]
mod steering_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod surface_tests;

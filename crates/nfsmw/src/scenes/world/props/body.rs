//! Runtime rigid body for an original scenery placement.

use blackbox_collision::ground_reference::GroundReferenceCache;
use blackbox_collision::{BodyGeometry, BodyPrimitive, BoundsSet, GeometryOptions};
use blackbox_scenery::ObjectSpawner;
use blackbox_vehicle::rigid_body::{BodyState, Obb, RigidBody};
use glam::{Mat3, Mat4, Quat, Vec3};
use nfsmw_data::world::PropDynamics;

use crate::scenes::world::{
    object_geometry::{BodyGeometryFrame, primitive_at},
    space,
};

pub(super) struct PropBody {
    pub rigid: RigidBody,
    pub geometry: BodyGeometry,
    pub trigger_half: Vec3,
    pub attached: bool,
    pub moved: bool,
    pub previous: (Vec3, Quat),
    pub lifetime: super::lifetime::Lifetime,
    pub object_contact: bool,
    /// Allocated only for loose bodies that actually meet the world.
    pub terrain: Option<Box<GroundReferenceCache>>,
    initial: RigidBody,
    /// Original visual matrix, including any model scale/quantization.
    visual: Mat4,
    inverse_initial: Mat4,
}

/// A centre marker may be internal and therefore absent from the physical primitives.
fn centre_of_gravity(bounds: &BoundsSet, root: usize, geometry: &BodyGeometry) -> Vec3 {
    const CENTRE_MARKER: u32 = 0x28b0_bb8d;
    bounds
        .children(&bounds.nodes[root])
        .iter()
        .find(|child| child.name_hash == CENTRE_MARKER)
        .map_or_else(|| geometry.centre_of_gravity(), |child| Vec3::from_array(child.position))
}

/// The trigger and then the body each store a quaternion from the incoming matrix.
/// See the activation measurements in docs/specs/prop-attributes.md.
fn placement_rotation(authored: Quat) -> Quat {
    if !authored.is_normalized() {
        return authored.normalize();
    }
    let trigger = stored_rotation(Mat3::from_quat(authored));
    stored_rotation(Mat3::from_quat(trigger))
}

fn stored_rotation(m: Mat3) -> Quat {
    let (x, y, z) = (m.x_axis, m.y_axis, m.z_axis);
    let trace = y.y + z.z + x.x;
    if trace > 0.0 {
        let root = (1.0 + trace).sqrt();
        let v = Vec3::new(y.z - z.y, z.x - x.z, x.y - y.x) * (0.5 / root);
        return Quat::from_xyzw(v.x, v.y, v.z, 0.5 * root);
    }
    let mut i = usize::from(y.y > x.x);
    if z.z > m.col(i)[i] {
        i = 2;
    }
    let (j, k) = ((i + 1) % 3, (i + 2) % 3);
    let root = (m.col(i)[i] - (m.col(j)[j] + m.col(k)[k]) + 1.0).sqrt();
    let scale = 0.5 / root;
    let mut v = Vec3::ZERO;
    v[i] = 0.5 * root;
    v[j] = (m.col(i)[j] + m.col(j)[i]) * scale;
    v[k] = (m.col(i)[k] + m.col(k)[i]) * scale;
    let w = (m.col(j)[k] - m.col(k)[j]) * scale;
    Quat::from_xyzw(v.x, v.y, v.z, w)
}

impl PropBody {
    /// Runtime fragments are non-virgin births, preserving the mesh pose without placement attachment.
    pub fn fragment(
        bounds: &BoundsSet,
        root: usize,
        spec: &PropDynamics,
        pose: (Vec3, Quat),
        visual: Mat4,
    ) -> Option<Self> {
        let half = Vec3::from_array(bounds.nodes.get(root)?.half_dimensions).max(Vec3::splat(0.025));
        let geometry = BodyGeometry::from_bounds(
            bounds,
            root,
            GeometryOptions {
                fallback_half: half,
                fallback_shape: spec.fallback_shape,
                box_padding: spec.body.collision_box_pad,
                surface: spec.base_surface,
            },
        )?;
        let mut rigid = RigidBody::new(spec.mass, half, spec.tensor_scale, spec.body);
        rigid.place_with_stored_rotation(pose.0, pose.1);
        rigid.set_cog(centre_of_gravity(bounds, root, &geometry));
        let pose = (rigid.position, rigid.orientation);
        Some(Self {
            terrain: None,
            initial: rigid.clone(),
            rigid,
            geometry,
            trigger_half: half,
            attached: false,
            moved: true,
            previous: pose,
            lifetime: super::lifetime::Lifetime::default(),
            object_contact: false,
            visual,
            inverse_initial: pose_matrix(pose).inverse(),
        })
    }

    pub fn new(spawn: &ObjectSpawner, bounds: &BoundsSet, spec: &PropDynamics, visual: Mat4) -> Option<Self> {
        let root = bounds.nodes.first()?;
        let half = Vec3::from_array(root.half_dimensions).max(Vec3::splat(0.025));
        let options = GeometryOptions {
            fallback_half: half,
            fallback_shape: spec.fallback_shape,
            box_padding: spec.body.collision_box_pad,
            surface: spec.base_surface,
        };
        let geometry = BodyGeometry::from_bounds(bounds, 0, options)?;
        let mut rigid = RigidBody::new(spec.mass, half, spec.tensor_scale, spec.body);
        let orientation = Quat::from_array(spawn.orientation);
        let position = Vec3::from_array(spawn.position);
        if !position.is_finite() || !orientation.is_finite() || orientation.length_squared() < 1e-6 {
            return None;
        }
        // Placement expands the stored quaternion before normalizing the rigid rotation.
        let pivot = Vec3::from_array(root.pivot);
        let axis = Vec3::new(orientation.x, orientation.y, orientation.z);
        let cross = 2.0 * axis.cross(pivot);
        let offset = pivot + orientation.w * cross + axis.cross(cross);
        let orientation = placement_rotation(orientation);
        rigid.place_with_stored_rotation(position + offset, orientation);
        rigid.set_cog(centre_of_gravity(bounds, 0, &geometry));
        rigid.state = BodyState::Asleep;
        let previous = (rigid.position, rigid.orientation);
        let inverse_initial = pose_matrix(previous).inverse();
        Some(Self {
            terrain: None,
            initial: rigid.clone(),
            rigid,
            geometry,
            trigger_half: Vec3::from_array(root.half_dimensions),
            attached: spec.detach_impulse != 0.0,
            moved: false,
            previous,
            lifetime: super::lifetime::Lifetime::default(),
            object_contact: false,
            visual,
            inverse_initial,
        })
    }

    pub fn obb(&self, primitive: &BodyPrimitive) -> Obb {
        primitive_at(primitive, (self.rigid.position, self.rigid.orientation))
    }

    pub fn geometry_frame(&self) -> BodyGeometryFrame<'_> {
        BodyGeometryFrame { geometry: &self.geometry, previous: self.previous }
    }

    /// The drawn placement, `alpha` of the way through the current step. A resting body keeps the same bits every
    /// frame: interpolating between equal poses rounds differently for each `alpha`, and everything that is kept while
    /// a caster stands still (lamp shadows, the ray-traced scene) would be redone for it.
    pub fn transform(&self, alpha: f32) -> Mat4 {
        let (before, now) = (self.previous, (self.rigid.position, self.rigid.orientation));
        let pose = match before == now {
            true => now,
            false => (before.0.lerp(now.0, alpha), before.1.slerp(now.1, alpha)),
        };
        pose_matrix(pose) * self.inverse_initial * self.visual
    }

    /// How far the body is from the pose it was placed in.
    pub fn displacement(&self) -> f32 {
        self.rigid.position.distance(self.initial.position)
    }

    pub fn restore(&mut self, spec: &PropDynamics) {
        self.terrain = None;
        self.rigid = self.initial.clone();
        self.rigid.state = blackbox_vehicle::rigid_body::BodyState::Asleep;
        self.previous = (self.rigid.position, self.rigid.orientation);
        self.attached = spec.detach_impulse != 0.0;
        self.moved = false;
        self.object_contact = false;
        self.lifetime = super::lifetime::Lifetime::default();
    }
}

pub(super) fn pose_matrix(pose: (Vec3, Quat)) -> Mat4 {
    let r = Mat3::from_quat(pose.1);
    let convert = |v: Vec3| space::to_render(v.to_array());
    let rotation = Mat3::from_cols(convert(r.z_axis), convert(-r.x_axis), convert(r.y_axis));
    Mat4::from_rotation_translation(Quat::from_mat3(&rotation), convert(pose.0))
}

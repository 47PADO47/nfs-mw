//! Terrain settings and the per-step corner walk shared by vehicles and scenery.

use blackbox_collision::ground_reference::{
    GroundFace, GroundFaceCache, GroundReferenceCache, GroundReferenceSettings, RegionSettings,
};
use blackbox_vehicle::ground::{BodyPlane, Ground, GroundHit, SurfaceGrip, WheelPlane};
use glam::Vec3;
use std::cell::RefCell;

pub(super) const SETTINGS: GroundReferenceSettings = GroundReferenceSettings {
    region: RegionSettings {
        initial_expansion: 1.1,
        motion_threshold: 5.0,
        prediction: 2.5,
        padding: 0.1,
        maximum_radius: 25.0,
    },
    vertical_tolerance: 0.025,
    minimum_vertical_separation: -1.0,
    maximum_normal_y: 0.9999,
    edge_length_epsilon: 1e-6,
    continuation_mask: 4,
    instance_exclusion: 0,
    maximum_cell_span: 20,
    reuse_face: true,
    preserve_face: true,
};

/// The ground the corners of the body meet: the faces prepared for the body's terrain plane, walked with one face history
/// that starts at the face under the body's centre (`docs/specs/ground-contact-response.md`).
pub(super) struct BodyGround<'a> {
    fallback: &'a dyn Ground,
    faces: &'a [GroundFace],
    history: RefCell<GroundFaceCache>,
}

impl<'a> BodyGround<'a> {
    pub(super) fn new(fallback: &'a dyn Ground, reference: &'a GroundReferenceCache) -> Self {
        Self { fallback, faces: reference.faces(), history: RefCell::new(reference.history()) }
    }
}

impl Ground for BodyGround<'_> {
    fn hit(&self, origin: Vec3, dir: Vec3, max_distance: f32) -> Option<GroundHit> {
        self.fallback.hit(origin, dir, max_distance)
    }

    fn body_friction(&self, tag: u32) -> f32 {
        self.fallback.body_friction(tag)
    }

    fn world_friction(&self, tag: u32) -> f32 {
        self.fallback.world_friction(tag)
    }

    fn surface_grip(&self, tag: u32) -> SurfaceGrip {
        self.fallback.surface_grip(tag)
    }

    fn body_plane(&self, point: Vec3, tolerance: f32) -> BodyPlane {
        let settings = GroundReferenceSettings { vertical_tolerance: tolerance, ..SETTINGS };
        let plane = self.history.borrow_mut().update(point.to_array(), self.faces, &settings);
        if !plane.valid {
            return BodyPlane::Missed;
        }
        BodyPlane::Found(WheelPlane {
            normal: Vec3::from_array(plane.normal),
            separation: plane.separation,
            surface: self.surface_grip(plane.surface_hash),
        })
    }
}

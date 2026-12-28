//! What a renderer is given to draw one frame.

use glam::{Mat4, Vec3};

use crate::MeshHandle;

/// What happened to a frame handed to `render`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameStatus {
    /// The frame was drawn and presented.
    Presented,
    /// Nothing was drawn: the window is minimised or hidden, or the surface had to be reconfigured.
    Skipped,
}

/// What the next `render` does about the scene image, for a caller that knows nothing in the picture changed
/// ([`RenderBackend::set_scene_reuse`](crate::RenderBackend::set_scene_reuse)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SceneReuse {
    /// Draw the frame normally and forget any image kept earlier.
    #[default]
    Off,
    /// Draw the frame normally and keep its finished scene image (everything but the UI), so a later
    /// [`Reuse`](Self::Reuse) can show it again.
    Keep,
    /// Show the kept image instead of drawing the scene, then draw the UI over it. A backend with no valid kept image
    /// (see [`RenderBackend::scene_reuse_ready`](crate::RenderBackend::scene_reuse_ready)) draws the frame normally.
    Reuse,
}

/// A stable name for one placed object, the same from frame to frame while the object exists.
///
/// A renderer that keeps objects between frames (a retained-mode engine, or a temporal method that
/// needs last frame's transform for motion vectors) matches instances to its own entities with it.
/// The immediate-mode native renderer ignores it. Callers pick any scheme that is unique among the
/// instances of one frame, for example [`InstanceKey::new`] with a tile and an index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InstanceKey(pub u64);

impl InstanceKey {
    /// For an instance that lives one frame or has no identity worth keeping. Several instances
    /// may share it; a renderer treats each as new every frame.
    pub const TRANSIENT: Self = Self(u64::MAX);

    /// A key from a group (a tile, a car) and an index inside it (an instance, a part).
    /// `(u32::MAX, u32::MAX)` is reserved for [`TRANSIENT`](Self::TRANSIENT).
    pub const fn new(group: u32, index: u32) -> Self {
        Self(((group as u64) << 32) | index as u64)
    }

    /// The group and the index [`new`](Self::new) was given.
    pub const fn parts(self) -> (u32, u32) {
        ((self.0 >> 32) as u32, self.0 as u32)
    }

    pub const fn is_transient(self) -> bool {
        self.0 == Self::TRANSIENT.0
    }
}

/// Whether an instance casts a shadow onto the sun's shadow map, and whether it takes the sun's shadow. Both are on
/// unless a scene turns one off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShadowFlags {
    pub cast: bool,
    pub receive: bool,
}

impl Default for ShadowFlags {
    fn default() -> Self {
        Self { cast: true, receive: true }
    }
}

/// One placed copy of a mesh.
#[derive(Debug, Clone, Copy)]
pub struct Instance {
    pub mesh: MeshHandle,
    /// Object-to-world transform.
    pub transform: Mat4,
    /// Which object this is, from frame to frame.
    pub key: InstanceKey,
    /// Whether it casts and receives the sun's shadow. A renderer without shadows ignores this.
    pub shadow: ShadowFlags,
    /// Emission of materials that use an authored alpha mask.
    pub emission: f32,
    /// Fraction of ambient and reflected light blocked. Negative values compensate for a sheltered capture.
    pub environment_occlusion: f32,
    /// Signed forward speed in metres per second for surface runoff.
    pub forward_speed: f32,
    /// The scene object this instance belongs to: selects fixture emission power and excludes a fixture from
    /// shadowing its own light. Detached model parts share their placement's owner.
    pub owner_key: InstanceKey,
    /// The mesh's triangles are wound the other way round in this placement, beyond what a mirroring `transform`
    /// already does: data that stores a mirrored copy with the mirror baked into its vertices. See
    /// [`Instance::mirrored`].
    pub flip_winding: bool,
}

impl Instance {
    /// An instance with no identity ([`InstanceKey::TRANSIENT`]).
    pub const fn new(mesh: MeshHandle, transform: Mat4) -> Self {
        Self {
            mesh,
            transform,
            key: InstanceKey::TRANSIENT,
            shadow: ShadowFlags { cast: true, receive: true },
            emission: 0.0,
            environment_occlusion: 0.0,
            forward_speed: 0.0,
            owner_key: InstanceKey::TRANSIENT,
            flip_winding: false,
        }
    }

    /// An instance that keeps `key` from frame to frame.
    pub const fn keyed(mesh: MeshHandle, transform: Mat4, key: InstanceKey) -> Self {
        Self {
            mesh,
            transform,
            key,
            shadow: ShadowFlags { cast: true, receive: true },
            emission: 0.0,
            environment_occlusion: 0.0,
            forward_speed: 0.0,
            owner_key: key,
            flip_winding: false,
        }
    }

    /// The same instance with these shadow flags.
    pub const fn with_shadow(self, shadow: ShadowFlags) -> Self {
        Self { shadow, ..self }
    }

    /// The same instance with [`Instance::flip_winding`] set to `flip`.
    pub const fn with_flipped_winding(self, flip: bool) -> Self {
        Self { flip_winding: flip, ..self }
    }

    /// Whether this placement shows the mesh's back faces where its front faces would be: a `transform` that
    /// mirrors (negative determinant), or [`Instance::flip_winding`], but not both. Single-sided draws
    /// ([`crate::DrawRange::two_sided`]) of a mirrored instance keep the faces wound clockwise instead.
    pub fn mirrored(&self) -> bool {
        (self.transform.determinant() < 0.0) != self.flip_winding
    }
}

/// How view space maps to clip space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Projection {
    /// A perspective with no far plane and **reverse Z** (depth 1 at the near plane, 0 at infinity),
    /// for wgpu's clip space (Y up).
    PerspectiveInfiniteReverse {
        /// Vertical field of view in radians.
        fov_y: f32,
        /// Width over height.
        aspect: f32,
        /// Distance of the near plane.
        near: f32,
    },
    /// No projection: positions are already in clip space (2D frames, with the view the identity).
    Identity,
}

impl Projection {
    /// View space to clip space.
    pub fn matrix(&self) -> Mat4 {
        match *self {
            Self::PerspectiveInfiniteReverse { fov_y, aspect, near } => {
                glam::camera::rh::proj::directx::perspective_infinite_reverse(fov_y, aspect, near)
            }
            Self::Identity => Mat4::IDENTITY,
        }
    }
}

/// Linear fog between two distances from the camera, towards the frame's clear colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fog {
    /// Distance where the fog begins.
    pub start: f32,
    /// Distance where the fog is complete.
    pub end: f32,
}

/// Atmospheric scattering fog, which replaces the linear fog on the world surfaces when set: per-channel
/// Rayleigh and Mie coefficients, the Mie anisotropy `g`, and the unit direction towards the sun.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scattering {
    pub rayleigh: [f32; 3],
    pub mie: [f32; 3],
    pub g: f32,
    pub to_sun: Vec3,
    /// Scales view distance before extinction and in-scattering, bounded by the surface shader.
    pub distance_scale: f32,
    /// Authored multiplier of the in-scattered light.
    pub in_scatter_scale: f32,
    /// How foggy the air is, 0 to 1. Fog looks alike on every material and lights up at night; clear air keeps each
    /// material family's own rules.
    pub fog: f32,
    /// Where that fog lies.
    pub bank: FogBank,
}

/// The shape of weather fog. The default is even fog at every height.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FogBank {
    /// The height up to which it is thickest, metres.
    pub base: f32,
    /// How fast it thins above that, per metre.
    pub thinning: f32,
    /// How far one sees in it, metres; it leaves what is near clearer. 0 lets it thicken evenly with the distance.
    pub sight: f32,
    /// How much brighter it is towards the sun. Below 0, at night: how much darker overhead than at the horizon.
    pub glow: f32,
}

/// Scene surface lighting. Materials select the ambient, diffuse and specular terms they support.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceLight {
    /// Directional shadow strength, separate from diffuse and ambient intensity.
    pub shadow_strength: f32,
    pub ambient: [f32; 3],
    /// Authored ambient intensity, separate from the presence of this light.
    pub ambient_alpha: f32,
    pub diffuse: [f32; 3],
    /// Highlight colour used by material families with a specular response.
    pub specular: [f32; 3],
    /// Exponent of the material's specular response; supplied by the game, not a renderer default.
    pub specular_power: f32,
    /// Intensity of a supplied projected reflection; independent of highlight RGB.
    pub reflection_scale: f32,
    /// Highlight attenuation for the reflective surface family, independent of wet reflections.
    pub reflective_specular_scale: f32,
}

/// Per-frame scene parameters.
///
/// The matrices are the camera's own, never jittered: a renderer that jitters for temporal methods
/// does it itself, and scene culling keeps using these.
#[derive(Debug, Clone, Copy)]
pub struct FrameParams {
    /// World to view space.
    pub view: Mat4,
    pub projection: Projection,
    pub camera_position: Vec3,
    /// Direction the light travels (world space).
    pub light_dir: Vec3,
    pub clear_color: [f32; 3],
    /// Fog towards `clear_color`, or `None` for no fog.
    pub fog: Option<Fog>,
    /// Scattering fog for the world surfaces, or `None` to use `fog`.
    pub scattering: Option<Scattering>,
    /// Surface light colours and specular response, or `None` for the fixed terms.
    pub surface_light: Option<SurfaceLight>,
    /// The camera jumped (a teleport, a scene or camera switch): a renderer that reuses the last
    /// frame (temporal anti-aliasing, temporal upscalers) drops its history.
    pub camera_cut: bool,
    /// The sun's shadow settings for this frame, or `None` for the world's (the quality setting, the renderer's bias).
    pub shadow_tuning: Option<crate::settings::ShadowTuning>,
}

impl FrameParams {
    /// World to clip space.
    pub fn view_proj(&self) -> Mat4 {
        self.projection.matrix() * self.view
    }

    /// Whether the view mirrors the world (negative determinant), as a reflection does: every triangle's winding
    /// is reversed on screen, so a single-sided draw keeps its clockwise faces instead.
    pub fn mirrored_view(&self) -> bool {
        self.view.determinant() < 0.0
    }

    /// The fog distances in the form shaders read them: no fog is `f32::MAX` for both.
    pub fn fog_range(&self) -> [f32; 2] {
        match self.fog {
            Some(Fog { start, end }) => [start, end],
            None => [f32::MAX, f32::MAX],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip_their_parts_and_never_collide_with_transient() {
        let key = InstanceKey::new(7, 99);
        assert_eq!(key.parts(), (7, 99));
        assert!(!key.is_transient());
        assert!(InstanceKey::TRANSIENT.is_transient());
        assert_ne!(InstanceKey::new(0, 0), InstanceKey::TRANSIENT);
        assert_ne!(InstanceKey::new(1, 0), InstanceKey::new(0, 1));
    }

    #[test]
    fn instances_without_a_key_are_transient() {
        let mesh = MeshHandle::from_raw(1);
        assert!(Instance::new(mesh, Mat4::IDENTITY).key.is_transient());
        assert_eq!(Instance::keyed(mesh, Mat4::IDENTITY, InstanceKey::new(1, 2)).key.parts(), (1, 2));
    }

    #[test]
    fn view_proj_is_the_projection_times_the_view() {
        let view = glam::camera::rh::view::look_at_mat4(Vec3::new(0.0, -5.0, 1.0), Vec3::new(0.0, 5.0, 1.0), Vec3::Z);
        let projection = Projection::PerspectiveInfiniteReverse { fov_y: 1.0, aspect: 1.5, near: 0.1 };
        let frame = FrameParams {
            view,
            projection,
            camera_position: Vec3::ZERO,
            light_dir: Vec3::NEG_Z,
            clear_color: [0.0; 3],
            fog: None,
            scattering: None,
            surface_light: None,
            camera_cut: false,
            shadow_tuning: None,
        };
        assert_eq!(frame.view_proj(), projection.matrix() * view);
        let ndc = frame.view_proj() * Vec3::new(0.0, -4.0, 1.0).extend(1.0);
        assert!((ndc.x / ndc.w).abs() < 1e-5 && ndc.z > 0.0, "a point ahead is on the centre line in front");
    }

    #[test]
    fn the_identity_projection_leaves_the_view_alone() {
        let frame = FrameParams {
            view: Mat4::IDENTITY,
            projection: Projection::Identity,
            camera_position: Vec3::ZERO,
            light_dir: Vec3::NEG_Z,
            clear_color: [0.0; 3],
            fog: None,
            scattering: None,
            surface_light: None,
            camera_cut: false,
            shadow_tuning: None,
        };
        assert_eq!(frame.view_proj(), Mat4::IDENTITY);
    }

    #[test]
    fn mirroring_comes_from_the_transform_or_the_flag_but_not_both() {
        let mesh = MeshHandle::from_raw(1);
        let mirror = Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0));
        assert!(!Instance::new(mesh, Mat4::IDENTITY).mirrored());
        assert!(Instance::new(mesh, mirror).mirrored());
        assert!(Instance::new(mesh, Mat4::IDENTITY).with_flipped_winding(true).mirrored());
        assert!(!Instance::new(mesh, mirror).with_flipped_winding(true).mirrored());
        // A rotation by half a turn and a uniform scale keep the winding.
        let turned = Mat4::from_rotation_z(std::f32::consts::PI) * Mat4::from_scale(Vec3::splat(3.0));
        assert!(!Instance::new(mesh, turned).mirrored());
    }

    #[test]
    fn a_flipped_view_is_mirrored() {
        let view = glam::camera::rh::view::look_at_mat4(Vec3::new(0.0, -5.0, 1.0), Vec3::ZERO, Vec3::Z);
        let mut frame = FrameParams {
            view,
            projection: Projection::Identity,
            camera_position: Vec3::ZERO,
            light_dir: Vec3::NEG_Z,
            clear_color: [0.0; 3],
            fog: None,
            scattering: None,
            surface_light: None,
            camera_cut: false,
            shadow_tuning: None,
        };
        assert!(!frame.mirrored_view());
        frame.view = Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0)) * view;
        assert!(frame.mirrored_view());
    }

    #[test]
    fn no_fog_is_the_far_away_range() {
        let mut frame = FrameParams {
            view: Mat4::IDENTITY,
            projection: Projection::Identity,
            camera_position: Vec3::ZERO,
            light_dir: Vec3::NEG_Z,
            clear_color: [0.0; 3],
            fog: None,
            scattering: None,
            surface_light: None,
            camera_cut: false,
            shadow_tuning: None,
        };
        assert_eq!(frame.fog_range(), [f32::MAX; 2]);
        frame.fog = Some(Fog { start: 5.0, end: 9.0 });
        assert_eq!(frame.fog_range(), [5.0, 9.0]);
    }
}

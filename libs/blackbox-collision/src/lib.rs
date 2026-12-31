//! Static world collision and collision bounds of EA Black Box games (Need for Speed: Most Wanted).
//! Spec: `docs/formats/collision.md`.
//!
//! - [`CollisionPack`]: one streaming section's collision (`0x3B801`): instances placing
//!   [`Article`]s, which hold triangle [`Strip`]s, [`Barrier`]s and a surface table.
//! - [`Grid`]: the world-wide xz grid (`0x3B800`) that says which instances a place can touch.
//! - [`BoundsSet`]: the collision boxes and spheres of a car or prop (`0x8003B900`).
//! - [`CollisionWorld`]: loaded packs plus the grid, with a segment query
//!   ([`CollisionWorld::ray_cast`]).
//!
//! Coordinates are the game's physics space: x right, y up, z forward, metres. This crate never
//! touches the filesystem: it takes bytes.

mod article;
mod barrier_query;
mod body_fit;
mod body_geometry;
mod bounds;
mod bounds_writer;
mod bytes;
mod camera_query;
pub mod carp;
mod error;
mod face_cache;
mod grid;
pub mod ground_reference;
mod groups;
mod instance;
mod math;
mod object;
mod pack;
mod pack_writer;
mod query;
mod track_box;
mod window;
mod world;

#[cfg(test)]
mod tests;

pub use article::{
    Article, BARRIER_TWO_SIDED, Barrier, PackedVert, RADIUS_SCALE, STRIP_FACING_UNKNOWN, STRIP_UP_FACING,
    SURFACE_NO_GROUND, Strip, Triangle, VERT_SCALE,
};
pub use barrier_query::WorldBarrier;
pub use body_fit::{BodyLimits, FitOptions, fit_body};
pub use body_geometry::{BodyGeometry, BodyMesh, BodyPrimitive, GeometryOptions};
pub use bounds::{Bounds, BoundsSet, Shape, find_bounds, flags as bounds_flags, read_bounds_sets};
pub use bounds_writer::write_bounds_pack;
pub use error::{Error, Result};
pub use grid::{Grid, GridNode, InstanceRef};
pub use instance::{FLAG_DYNAMIC, FLAG_Y_NOT_UP, Instance};
pub use math::Vec3;
pub use object::Object;
pub use pack::{CollisionPack, GROUP_EXCLUSION, read_collision_packs};
pub use pack_writer::{MAX_TRIANGLES_PER_ARTICLE, SoupOptions, SoupReport, SoupTriangle, write_soup_pack};
pub use query::{Hit, HitKind, RayOptions};
pub use track_box::TrackBox;
pub use window::CandidateSet;
pub use world::CollisionWorld;

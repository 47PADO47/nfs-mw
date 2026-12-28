//! The streamed city. `TRACKS/<track>.BUN` holds the streaming index;
//! `TRACKS/STREAM<track>.BUN` holds the sections (textures, solids, scenery).
//! See `docs/formats/maps.md`.
//!
//! Sections come in two kinds: map tiles (with a position) and shared sets
//! (V/X/Y/Z: shared models and textures). Every scenery instance resolves to a
//! solid in its own tile or in a shared set, never in another tile, so shared
//! sets stay loaded and tiles stream independently.

mod assets;
pub mod carbon;
mod coarse;
pub mod emitter_placements;
pub mod explosion_fx;
pub mod finish_fx;
mod globals;
pub mod heli_sheet;
mod index;
pub mod lights;
pub mod mesh_animation;
pub mod moment;
pub mod object_fx;
mod picture;
mod props;
pub mod scene_cars;
mod section;
pub mod sequences;
mod streamer;

pub use assets::SharedAssets;
pub use coarse::{FinerLevels, MayCoarsen};
pub use globals::{GLOBAL_TEXTURE_FILES, GlobalTextures, load_global_textures};
pub use index::WorldIndex;
pub use picture::{Picture, read_pictures};
pub use props::{LocalBox, PropCatalog, PropDynamics, PropKind, PropShape, boxes as prop_boxes};
pub use section::{SectionData, load_section, parse_section, solid_upload_bytes, texture_upload_bytes};
pub use streamer::{Prepare, SectionReader, Streamer, StreamerEvent};

/// The only track in NFS: Most Wanted: the city of Rockport.
pub const DEFAULT_TRACK: &str = "L2RA";

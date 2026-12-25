//! Record layouts per `SolidInfo` version.
//!
//! Each supported version gets one file with a [`SolidLayout`] constant. Add a
//! game by adding its version here once its layout is documented in
//! `docs/formats/models.md`.

mod carbon;
mod v16;
mod v18;

pub use carbon::CARBON;
pub use v16::V16;

/// Field offsets inside `SolidInfo`.
#[derive(Debug, Clone)]
pub struct InfoLayout {
    /// Alignment of the chunk payload.
    pub align: usize,
    pub version: usize,
    pub flags: usize,
    pub name_hash: usize,
    pub bounds_min: usize,
    pub bounds_max: usize,
    pub transform: usize,
    /// `i16` polygon count.
    pub num_polys: usize,
    /// `f32` polygon density, used by scenery LOD selection.
    pub density: usize,
    /// NUL-terminated name.
    pub name: usize,
}

/// Field offsets inside one shading-group record.
#[derive(Debug, Clone)]
pub struct GroupLayout {
    pub len: usize,
    pub bounds_min: usize,
    pub bounds_max: usize,
    /// Five u8 texture slots, then the u8 light-material index.
    pub texture_slots: usize,
    pub effect_id: usize,
    pub flags: usize,
    pub num_vertices: usize,
    pub num_triangles: usize,
    pub first_index: usize,
    pub num_indices: usize,
    /// 16 one-byte bone numbers: the blend-slot table of a skinned group.
    pub bone_table: usize,
}

/// Field offsets inside one position-marker record (`SolidMarkers`).
#[derive(Debug, Clone)]
pub struct MarkerLayout {
    pub len: usize,
    /// Alignment of the chunk payload.
    pub align: usize,
    pub name_hash: usize,
    pub int_param: usize,
    /// Two `f32`s.
    pub float_params: usize,
    /// 16 `f32`s, row-major.
    pub matrix: usize,
}

/// The vertices that carry a tangent after the common 36 bytes.
#[derive(Debug, Clone)]
pub struct TangentLayout {
    /// Effects whose vertices have one.
    pub effects: &'static [u32],
    pub stride: usize,
    /// Four `f32`s: the direction, then the handedness.
    pub tangent: usize,
    /// Two `f32`s, in the games that store a second UV pair with it.
    pub second_uv: Option<usize>,
}

/// Everything version-specific about a solid.
#[derive(Debug, Clone)]
pub struct SolidLayout {
    /// The `SolidInfo` version byte.
    pub version: u8,
    /// Which game(s) are known to use it, for messages and docs.
    pub used_by: &'static str,
    pub info: InfoLayout,
    pub group: GroupLayout,
    pub marker: MarkerLayout,
    pub groups_align: usize,
    pub indices_align: usize,
    pub vertices_align: usize,
    pub tangents: TangentLayout,
    /// Effects whose vertices have the normal last of the common 36 bytes: position, colour, uv, normal.
    pub normal_last_effects: &'static [u32],
    /// Effects whose vertices store the UV, the colour and then the normal after the position.
    pub uv_first_effects: &'static [u32],
    /// Effect declarations whose 60-byte vertices carry blend weights and blend slots (WorldBoneShader).
    pub skinned_effects: &'static [u32],
}

/// The layouts a version byte alone selects. [`CARBON`] is not among them: its solids carry the byte of [`V16`].
pub const LAYOUTS: &[&SolidLayout] = &[&v16::V16, &v18::V18];

/// Offset of the version byte in `SolidInfo`, shared by every known layout.
pub const VERSION_OFFSET: usize = 0x0C;

/// The layout for a `SolidInfo` version byte.
pub fn for_version(version: u8) -> Option<&'static SolidLayout> {
    LAYOUTS.iter().copied().find(|l| l.version == version)
}

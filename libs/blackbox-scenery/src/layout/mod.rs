//! Scenery record layouts per game.

mod carbon;
mod most_wanted;

pub use carbon::CARBON;
pub use most_wanted::MOST_WANTED;

/// `SceneryInfo`: which solid (per LOD) a scenery object uses.
#[derive(Debug, Clone)]
pub struct InfoLayout {
    pub len: usize,
    /// Payload alignment (1 = none).
    pub align: usize,
    /// `char[name_len]`.
    pub name: usize,
    pub name_len: usize,
    /// `u32[lods]`: `bStringHash` of the solid for each LOD, highest first.
    pub solid_keys: usize,
    pub lods: usize,
    pub radius: usize,
    pub hierarchy_hash: usize,
}

/// How the nine rotation values are stored.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RotationValues {
    /// `i16`, divided by this.
    Fixed(f32),
    /// `f32`.
    Float,
}

impl RotationValues {
    /// Bytes per value.
    pub(crate) fn size(self) -> usize {
        match self {
            Self::Fixed(_) => 2,
            Self::Float => 4,
        }
    }

    /// `value` as it is stored.
    pub(crate) fn stored(self, value: f32) -> Vec<u8> {
        match self {
            Self::Fixed(scale) => {
                let fixed = (value * scale).round().clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16;
                fixed.to_le_bytes().to_vec()
            }
            Self::Float => value.to_le_bytes().to_vec(),
        }
    }
}

/// `SceneryInstance`: one placed copy.
#[derive(Debug, Clone)]
pub struct InstanceLayout {
    pub len: usize,
    pub align: usize,
    pub bbox_min: usize,
    pub bbox_max: usize,
    pub exclude_flags: usize,
    pub preculler_index: usize,
    pub lighting_context: usize,
    pub position: usize,
    /// 9 values, row-major 3×3 (rows are the transformed x, y, z axes; may include scale).
    pub rotation: usize,
    pub rotation_values: RotationValues,
    pub info_index: usize,
}

/// How exclude flags hide instances per view (`docs/specs/scenery-visibility.md`).
#[derive(Debug, Clone)]
pub struct VisibilityRules {
    /// Instance flag bits that mean "also draw in this view" rather than "never draw".
    pub inverted_bits: u32,
    /// View flags of the normal player camera.
    pub player_view: u32,
}

/// Constants of the LOD choice (`docs/specs/scenery-lod.md`).
#[derive(Debug, Clone)]
pub struct LodRules {
    /// Added to the info radius before projecting.
    pub radius_pad: f32,
    /// Below this projected size, skip without further work.
    pub min_size: i32,
    /// Instance flag that adds `boost` pixels.
    pub boost_flag: u32,
    pub boost: i32,
    /// Minimum projected size to draw anything.
    pub draw_threshold: i32,
    /// Below this polygon count, the density test is skipped.
    pub poly_threshold: u16,
    pub density_floor: f32,
    pub density_threshold: f32,
    /// Minimum centre distance before density may select the coarse slot.
    pub coarse_distance: f32,
    pub detailed_slot: usize,
    pub coarse_slot: usize,
}

#[derive(Debug, Clone)]
pub struct SceneryLayout {
    pub used_by: &'static str,
    pub info: InfoLayout,
    pub instance: InstanceLayout,
    /// Offset of the u32 section number in `ScenerySectionHeader`.
    pub header_section_number: usize,
    pub hooks: HookLayout,
    /// What a scenery group record adds to the two bytes of each of its override indexes, before it is cut to a multiple of 4.
    pub group_record: usize,
    pub spawners: SpawnerLayout,
    pub visibility: VisibilityRules,
    pub lod: LodRules,
    pub sway: crate::sway::SwayRules,
}

/// A resident scenery instance's connection to the global override table.
#[derive(Debug, Clone)]
pub struct HookLayout {
    pub len: usize,
    pub align: usize,
    pub override_index: usize,
    pub instance_index: usize,
}

/// Placed physics object records, with a signed 16-bit count in the pack header.
#[derive(Debug, Clone)]
pub struct SpawnerLayout {
    pub align: usize,
    pub header_len: usize,
    pub count: usize,
    pub len: usize,
    pub orientation: usize,
    pub position: usize,
    pub model: usize,
    pub collision: usize,
    pub attributes: usize,
    pub override_index: usize,
    pub unique_id: usize,
    pub exclude_flags: usize,
}

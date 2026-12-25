//! NFS: Carbon (PC). The infos and hooks have the records of [`MOST_WANTED`]; an instance is 96 bytes, with its
//! flags between the box corners and a float rotation, and a spawner's position has no fourth value. Checked on all 1,148 scenery sections of `L5RA`
//! (`docs/formats/maps.md`). The view and detail rules are Most Wanted's: Carbon's own are not researched.

use super::{InstanceLayout, MOST_WANTED, RotationValues, SceneryLayout, SpawnerLayout};

pub const CARBON: SceneryLayout = SceneryLayout {
    used_by: "NFS: Carbon (PC)",
    instance: InstanceLayout {
        len: 96,
        align: 0x10,
        bbox_min: 0x00,
        exclude_flags: 0x0C,
        bbox_max: 0x10,
        preculler_index: 0x1C,
        lighting_context: 0x1E,
        position: 0x20,
        rotation: 0x2C,
        rotation_values: RotationValues::Float,
        info_index: 0x54,
    },
    group_record: 0x18,
    spawners: SpawnerLayout {
        count: 10,
        model: 28,
        collision: 32,
        attributes: 36,
        override_index: 40,
        unique_id: 44,
        exclude_flags: 48,
        ..MOST_WANTED.spawners
    },
    ..MOST_WANTED
};

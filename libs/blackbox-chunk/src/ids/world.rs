//! Streamed worlds: `docs/formats/maps.md`.

/// `TrackStreamingSections`: the streaming index in the track metadata file.
pub const TRACK_STREAMING_SECTIONS: u32 = 0x0003_4110;
/// Free-standing fixed collision boxes in the track metadata.
pub const TRACK_OBB: u32 = 0x0003_4191;
pub const SCENERY_SECTION: u32 = 0x8003_4100;
/// Named render parts (`docs/formats/model-hierarchies.md`).
pub const MODEL_HIERARCHY_TREE: u32 = 0x8003_410B;
pub const MODEL_HIERARCHY: u32 = 0x0003_410C;
pub const SCENERY_SECTION_HEADER: u32 = 0x0003_4101;
pub const SCENERY_INFOS: u32 = 0x0003_4102;
pub const SCENERY_INSTANCES: u32 = 0x0003_4103;
pub const SCENERY_TREE_NODES: u32 = 0x0003_4105;
pub const SCENERY_OVERRIDE_HOOKS: u32 = 0x0003_4106;
/// Placed physics objects (`docs/formats/prop-spawners.md`).
pub const SMOKEABLE_SPAWNERS: u32 = 0x0003_4027;
pub const SCENERY_PRECULLER_INFOS: u32 = 0x0003_4107;
/// `SceneryOverrideInfos`: the flags a scenery group writes into each instance it switches (`docs/formats/maps.md`).
pub const SCENERY_OVERRIDE_INFOS: u32 = 0x0003_4108;
/// `SceneryGroups`: scenery instances switched on and off together, such as the race gates (`docs/specs/career-regions.md` section 1.2).
pub const SCENERY_GROUPS: u32 = 0x0003_4109;
/// `VisibleSectionManager`: zones and what each one loads and draws.
pub const VISIBLE_SECTION_MANAGER: u32 = 0x8003_4150;
pub const VISIBLE_SECTION_MANAGER_INFO: u32 = 0x0003_4151;
pub const VISIBLE_SECTION_BOUNDARIES: u32 = 0x0003_4152;
pub const DRIVABLE_SCENERY_SECTIONS: u32 = 0x0003_4153;
pub const LOADING_SECTIONS: u32 = 0x0003_4155;
/// `TrackInfos`: the track table (`docs/formats/minimap.md` has the fields the minimap reads).
pub const TRACK_INFOS: u32 = 0x0003_4201;
/// `TrackPathManager`: container of the track path zones and barriers (`docs/formats/road-network.md`).
pub const TRACK_PATH_MANAGER: u32 = 0x8003_4147;
/// `TrackPathZones`: the polygons that tag areas of the track (traffic patterns, tunnels, no-spawn...).
pub const TRACK_PATH_ZONES: u32 = 0x0003_414A;
/// `TrackPathBarriers`: the lines AI routes may not cross while their scenery group is on (`docs/formats/road-network.md`).
pub const TRACK_PATH_BARRIERS: u32 = 0x0003_414D;
/// `HeliSheet`: one per drivable section in `STREAM<track>.BUN` (the helicopter's height floor; `docs/formats/pursuit-data.md` §1).
pub const HELI_SHEET: u32 = 0x0003_4159;
/// `CarpWGrid` (`UWorld`): the world map tree: collision grid and road network.
pub const CARP_WGRID: u32 = 0x0003_B800;
/// `CarpWCollisionPack`: one section's static collision (`CARP` blob).
pub const CARP_WCOLLISION_PACK: u32 = 0x0003_B801;
/// Event state machines, actions and event lists (`docs/formats/event-sequences.md`).
pub const EVENT_SEQUENCES: u32 = 0x0003_B811;
/// `BoundsPack`: container of collision bounds (cars in `GlobalB.lzc`, props in the world file).
pub const BOUNDS_PACK: u32 = 0x8003_B900;
pub const BOUNDS: u32 = 0x0003_B901;

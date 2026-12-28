//! The data of a pursuit breaker's cinematic moment: which marker kind each moment scene plays at, where the track
//! puts those markers, and the camera tracks of the scenes. Spec: `docs/specs/pursuit-breaker-moment.md`.
//!
//! Three installed sources: the scene candidate table in `GLOBAL/InGameB.bun` (`SceneCandidateData`, the moment list
//! at 0xC9C), the camera packs of the same file (the NIS pack, one set per scene hash, read by [`crate::nis`]), and the
//! track position markers of `TRACKS/L2RA.BUN` (`TrackPositionMarkers`, 0x30-byte records).

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::{Context, Result};
use blackbox_chunk::find;
use blackbox_chunk::find_all;
use blackbox_chunk::ice::Track;
use blackbox_hash::bstring_hash;
use game_install::GameDir;
use glam::Vec3;

use crate::memo;
use crate::nis::{CameraLibrary, track_numbered};
use crate::shared;

/// The candidate table inside the anim directory.
const CANDIDATE_DATA: u32 = 0x0003_7070;
/// The moment list of the candidate table: a count at 0x14, the records (scene hash, marker kind) from 0xC9C.
const MOMENT_COUNT: usize = 0x14;
const MOMENT_LIST: usize = 0xC9C;
const MOMENT_LIMIT: usize = 64;
/// The special car lists of the candidate table: a count at 0x18, the records (scene hash, list code) from 0xE9C.
const CAR_LIST_COUNT: usize = 0x18;
const CAR_LIST_LIST: usize = 0xE9C;
const CAR_LIST_LIMIT: usize = 55;
/// `TrackPositionMarkers`.
const POSITION_MARKERS: u32 = 0x0003_4146;
const MARKER_LEN: usize = 0x30;

/// The marker names by kind. The first column of the moment list indexes it.
pub const MARKER_NAMES: [&str; 21] = [
    "CameraCutMoment",
    "GasStationMoment",
    "FirehallMoment",
    "PoliceStationMoment",
    "WaterTowerMoment",
    "PorchCollapseMoment",
    "SignageCollapseMoment",
    "ScaffoldingCollapseMoment",
    "GazeboCollapseMoment",
    "FishMarketMoment",
    "BoatKnockdownMoment",
    "CopHitsObstructionMoment",
    "BustedMomentMarker",
    "TollboothMarker",
    "GarageMarker",
    "PoliceStationGroundMoment",
    "DriveInMoment",
    "TrailerParkMoment",
    "TorusRoofMoment",
    "AmphitheatreMoment",
    "StripMallMoment",
];

/// The moment recordings the sound queues near breaker markers: marker kind (an index of [`MARKER_NAMES`]) and the
/// `aud_moment_strm` collection it holds ready, in the original's table order. Spec: `scenery-effect-audio.md`.
pub const QUEUED_MOMENTS: [(usize, &str); 15] = [
    (1, "expl_gas_station"),
    (2, "comm_tower_crash"),
    (15, "comm_tower_crash"),
    (4, "wtr_tower_crash"),
    (5, "porch"),
    (6, "gate"),
    (7, "scaffold_crash_big"),
    (8, "gazebo_crash"),
    (9, "fish_sign_crash"),
    (10, "boat_fall"),
    (17, "trailer_park"),
    (19, "amphitheatre"),
    (20, "stripmall"),
    (16, "drive_in"),
    (18, "torus"),
];

/// The marker name of a pursuit breaker's map icon: the game gives every track position marker of this name a breaker
/// icon (`GManager::RefreshTrackMarkerIcons`, icon type 12). Spec: `docs/specs/pursuit-breakers.md` ("Map icons").
pub const ICON_MARKER: &str = "IconMarker";

/// One placed marker. The position is in render space (x forward, y left, z up).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Marker {
    pub position: Vec3,
    /// 16-bit angle, 65536 per turn.
    pub angle: u16,
}

/// What the installed files say about moments.
#[derive(Debug, Clone, Default)]
pub struct MomentData {
    /// Scene hash to marker kind (an index of [`MARKER_NAMES`]).
    pub kinds: BTreeMap<u32, u32>,
    /// Scene hash to its special car list code (`super::scene_cars`).
    pub car_lists: BTreeMap<u32, i32>,
    /// Marker name hash to the markers of that name, in file order.
    pub markers: BTreeMap<u32, Vec<Marker>>,
    /// The NIS camera sets of the install: the scene's camera tracks by scene hash.
    pub cameras: Arc<CameraLibrary>,
}

/// The hash a scene name has in the files.
pub fn scene_hash(name: &str) -> u32 {
    bstring_hash(name)
}

/// The two inputs of a marker's score: how far it is and how much it faces another way. The score adds up to 12.5 m
/// for a marker turned right around from the heading.
const ANGLE_BONUS: f32 = 25.0;

impl MomentData {
    /// The installed data: candidates from `InGameB.bun`, the camera sets of `cameras` (read from the same file), and
    /// markers from `L2RA.BUN`.
    pub fn read(ingame: &[u8], l2ra: &[u8], cameras: Arc<CameraLibrary>) -> Result<Self> {
        let mut data = Self { cameras, ..Self::default() };
        let candidates = find(ingame, CANDIDATE_DATA).context("no scene candidate table")?;
        data.read_kinds(candidates.payload)?;
        for chunk in find_all(l2ra, POSITION_MARKERS) {
            data.read_markers(chunk.aligned_payload(16));
        }
        Ok(data)
    }

    fn read_kinds(&mut self, table: &[u8]) -> Result<()> {
        let word = |at: usize| -> Option<u32> { Some(u32::from_le_bytes(table.get(at..at + 4)?.try_into().ok()?)) };
        let count = word(MOMENT_COUNT).context("candidate table too short")? as usize;
        for i in 0..count.min(MOMENT_LIMIT) {
            let at = MOMENT_LIST + 8 * i;
            let (Some(scene), Some(kind)) = (word(at), word(at + 4)) else { break };
            self.kinds.insert(scene, kind);
        }
        let count = word(CAR_LIST_COUNT).context("candidate table too short")? as usize;
        for i in 0..count.min(CAR_LIST_LIMIT) {
            let at = CAR_LIST_LIST + 8 * i;
            let (Some(scene), Some(code)) = (word(at), word(at + 4)) else { break };
            self.car_lists.insert(scene, code as i32);
        }
        Ok(())
    }

    fn read_markers(&mut self, payload: &[u8]) {
        let wanted: BTreeMap<u32, &str> =
            MARKER_NAMES.iter().chain([&ICON_MARKER]).map(|name| (bstring_hash(name), *name)).collect();
        let float = |record: &[u8], at: usize| f32::from_le_bytes(record[at..at + 4].try_into().expect("four bytes"));
        for record in payload.as_chunks::<MARKER_LEN>().0 {
            let name = u32::from_le_bytes(record[8..12].try_into().expect("four bytes"));
            if !wanted.contains_key(&name) {
                continue;
            }
            let position = Vec3::new(float(record, 0x10), float(record, 0x14), float(record, 0x18));
            let angle = u16::from_le_bytes([record[0x20], record[0x21]]);
            self.markers.entry(name).or_default().push(Marker { position, angle });
        }
    }

    /// This data with `markers` of another track added (already in this world's places), by name hash.
    pub fn with_markers(&self, markers: &BTreeMap<u32, Vec<Marker>>) -> Self {
        let mut data = self.clone();
        for (&name, more) in markers {
            data.markers.entry(name).or_default().extend(more.iter().copied());
        }
        data
    }

    /// Every marker that queues a moment recording, with that recording's collection key, in table then file order.
    pub fn queued_moments(&self) -> Vec<(Vec3, u32)> {
        QUEUED_MOMENTS
            .iter()
            .flat_map(|&(kind, moment)| {
                let markers = self.markers.get(&bstring_hash(MARKER_NAMES[kind])).map_or(&[][..], Vec::as_slice);
                markers.iter().map(move |m| (m.position, blackbox_attrib::vlt_hash(moment)))
            })
            .collect()
    }

    /// The special car list code of a scene (`super::scene_cars`), `None` when it names none.
    pub fn car_list_of(&self, scene: u32) -> Option<i32> {
        self.car_lists.get(&scene).copied()
    }

    /// The marker kind a scene plays at.
    pub fn kind_of(&self, scene: u32) -> Option<u32> {
        self.kinds.get(&scene).copied()
    }

    /// The marker the scene plays at nearest to `position` (render space), facing most like `heading` (a 16-bit
    /// angle). The score is the distance plus [`ANGLE_BONUS`] times the turn between the two angles as a share of a
    /// turn (at most half). Returns the marker and its score.
    pub fn closest_marker(&self, scene: u32, position: Vec3, heading: u16) -> Option<(Marker, f32)> {
        let name = MARKER_NAMES.get(self.kind_of(scene)? as usize)?;
        let markers = self.markers.get(&bstring_hash(name))?;
        markers
            .iter()
            .map(|m| (*m, m.position.distance(position) + turn(m.angle, heading) * ANGLE_BONUS))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The places of the pursuit breakers' map icons, in file order.
    pub fn icon_markers(&self) -> &[Marker] {
        self.markers.get(&bstring_hash(ICON_MARKER)).map_or(&[], Vec::as_slice)
    }

    /// Camera track `index` of the scene (`Track 0`, `Track 1`...).
    pub fn track(&self, scene: u32, index: usize) -> Option<&Track> {
        track_numbered(self.cameras.nis_set(scene)?, index)
    }
}

/// The markers of a track file (`TRACKS/*.BUN`) that moments and the breakers' icons read, by name hash.
pub fn track_markers(track: &[u8]) -> BTreeMap<u32, Vec<Marker>> {
    let mut data = MomentData::default();
    for chunk in find_all(track, POSITION_MARKERS) {
        data.read_markers(chunk.aligned_payload(16));
    }
    data.markers
}

/// How far apart two 16-bit angles are, as a share of a turn: 0 for the same, 0.5 for opposite.
fn turn(a: u16, b: u16) -> f32 {
    let d = a.wrapping_sub(b);
    f32::from(d.min(d.wrapping_neg())) / 65536.0
}

/// The moment data of the install, read once per session.
pub fn load(dir: &GameDir) -> Result<Arc<MomentData>> {
    let ingame = shared::ingame_b(dir)?;
    let l2ra = shared::l2ra(dir)?;
    let cameras = CameraLibrary::load(dir)?;
    memo(dir, &[shared::ingame_b_file(dir), shared::L2RA_FILE], || MomentData::read(&ingame, &l2ra, cameras))
}

#[cfg(test)]
#[path = "moment_tests.rs"]
mod tests;

//! Quick Race: the list of tracks the player can pick from and the pick itself. The list is the races of the install's
//! gameplay data; it is read on a worker thread when the front end starts, so the track screen has it by the time it is
//! opened (`track_select.rs`). Spec: `docs/specs/frontend-menus.md` section 5, `docs/specs/race-mode.md` section 11.

use std::sync::{Arc, OnceLock};

use blackbox_minimap::Calibration;
use game_install::GameDir;
use nfsmw_data::gameplay::{GameplayData, Race, RaceType};

use super::challenge_series::{Crop, map_texture, route_on_map};
use super::custom_race::Region;
use crate::i18n::{self, Args};

/// One track of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    /// The race's collection name, what `race start` takes.
    pub name: String,
    /// The line the screen shows: the kind and the event, for example `Sprint 10.2.1`.
    pub title: String,
    /// The race kind as the screen's second line shows it, in the language of the time the board was read.
    pub kind: String,
    /// The route length in metres, from the checkpoints and the finish (0 when there is none).
    pub length: f32,
    /// The race type, which picks the Quick Play brief's icon and mode name.
    pub race_type: RaceType,
    /// `RaceLength`: the route in metres as the data stores it, 0 when it has none (`brief_length`).
    pub route: f32,
    /// The laps the race runs with its own values (`NumLaps`, at least one).
    pub laps: u32,
    /// The opponents the race lists (`Opponents`); the number a race starts with unless the player sets another.
    pub opponents: usize,
    /// The Blacklist bin that owns this race. Reverse events can move to another rival.
    pub bin: Option<u8>,
    /// The event id the language table and the map picture are named by (`10.2.1`).
    pub event: String,
    /// The race's region, `None` when the data names none the front end knows.
    pub region: Option<Region>,
    /// The race is open from the start of a career (`InitiallyUnlocked`).
    pub open_at_start: bool,
    /// The part of the map picture the track list zooms to, and the picture's texture (`TRACK_MAP_<event id>`).
    pub crop: Crop,
    pub map_texture: u32,
}

/// The tracks, in the order the screen steps through them.
#[derive(Debug, Default)]
pub struct Board {
    pub tracks: Vec<Track>,
}

static BOARD: OnceLock<Arc<Board>> = OnceLock::new();

/// Starts reading the track list in the background. Does nothing when it was started already.
pub fn load_in_background(dir: &GameDir) {
    if BOARD.get().is_some() {
        return;
    }
    let dir = dir.clone();
    let spawned = std::thread::Builder::new().name("quick-race-board".into()).spawn(move || {
        let map = nfsmw_data::minimap::open_city_calibration(&dir).ok();
        let board = match nfsmw_data::gameplay::cached(&dir) {
            Ok(data) => Board::from_data(&crate::palmont::with_races(data), map.as_ref()),
            Err(e) => {
                log::warn!("quick race: no track list: {e:#}");
                Board::default()
            }
        };
        log::info!("quick race: {} track(s)", board.tracks.len());
        let _ = BOARD.set(Arc::new(board));
    });
    if let Err(e) = spawned {
        log::warn!("quick race: cannot read the track list: {e}");
    }
}

/// The track list, once it has been read.
pub fn board() -> Option<Arc<Board>> {
    BOARD.get().cloned()
}

impl Board {
    /// The races a quick race can run: every type the world runs except the pursuit challenges, by event id.
    pub fn from_data(data: &GameplayData, map: Option<&Calibration>) -> Self {
        let mut tracks: Vec<(Vec<u32>, Track)> = data
            .races
            .iter()
            .filter(|r| matches!(r.race_type, Some(t) if t != RaceType::Challenge))
            .filter(|r| r.race_type.is_some_and(|t| t != RaceType::CheckpointRace) && r.start.is_some())
            .filter(|r| r.finish.is_some() || !r.checkpoints.is_empty())
            .filter(|r| !r.params.never_in_quick_race)
            .map(|r| {
                let track = track_of(data, r, map);
                (event_key(&track.event), track)
            })
            .collect();
        tracks.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
        Self { tracks: tracks.into_iter().map(|(_, t)| t).collect() }
    }

    /// Whether the list has races of Palmont.
    pub fn has_palmont(&self) -> bool {
        self.tracks.iter().any(Track::is_in_palmont)
    }

    /// The list without the races of Palmont, for a world without the city.
    pub fn without_palmont(&self) -> Self {
        Self { tracks: self.tracks.iter().filter(|track| !track.is_in_palmont()).cloned().collect() }
    }
}

/// Sort numerically, with a suffix after the forward event of the same number.
fn event_key(id: &str) -> Vec<u32> {
    id.split('.').map(|part| part.parse().unwrap_or(u32::MAX)).collect()
}

/// The catalogue message of a race kind's name; `None` (no kind) and the kinds without a name of their own read "Race".
fn kind_message(kind: Option<RaceType>) -> &'static str {
    match kind {
        Some(RaceType::Sprint) => "career-race-kind-sprint",
        Some(RaceType::Circuit) => "career-race-kind-circuit",
        Some(RaceType::Drag) => "career-race-kind-drag",
        Some(RaceType::Knockout) => "career-race-kind-knockout",
        Some(RaceType::Tollbooth) => "career-race-kind-tollbooth",
        Some(RaceType::SpeedTrap) => "career-race-kind-speedtrap",
        _ => "career-race-kind-race",
    }
}

fn owning_bin(data: &GameplayData, race: &Race) -> Option<u8> {
    let owner = data.bins.iter().find(|bin| bin.world_races.contains(&race.key) || bin.boss_races.contains(&race.key));
    let bin = match owner {
        Some(bin) => u8::try_from(bin.number).ok()?,
        None => crate::career::race_event_id(race).split('.').next()?.parse().ok()?,
    };
    (1..=15).contains(&bin).then_some(bin)
}

fn track_of(data: &GameplayData, race: &Race, map: Option<&Calibration>) -> Track {
    let kind = i18n::text(kind_message(race.race_type), &Args::new());
    let event = crate::career::race_event_id(race);
    let centres: Vec<glam::Vec3> = race
        .start
        .iter()
        .map(|s| s.position)
        .chain(race.checkpoints.iter().filter_map(|k| data.trigger(*k)).map(|t| t.position))
        .chain(race.finish.iter().filter_map(|k| data.trigger(*k)).map(|t| t.position))
        .collect();
    let length: f32 = centres.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
    Track {
        name: race.name.clone(),
        title: crate::palmont::track_name(&event).unwrap_or_else(|| format!("{kind} {event}")),
        kind,
        length,
        race_type: race.race_type.unwrap_or(RaceType::Sprint),
        route: race.params.route_length,
        laps: u32::try_from(race.laps).unwrap_or(1).max(1),
        opponents: race.params.opponents.len(),
        bin: owning_bin(data, race),
        region: race.region.as_deref().and_then(Region::of),
        open_at_start: race.params.initially_unlocked || race.params.quick_race_open,
        crop: map.map_or(Crop::WHOLE, |map| Crop::around(&route_on_map(data, race, map))),
        map_texture: map_texture(&event),
        event,
    }
}

impl Track {
    pub fn is_in_palmont(&self) -> bool {
        self.region == Some(Region::Palmont)
    }

    /// The length the Quick Play brief shows, in metres: the stored `RaceLength`, else the length of the route.
    pub fn brief_length(&self) -> f32 {
        match self.route > 0.0 {
            true => self.route,
            false => self.length,
        }
    }
}

impl Track {
    /// A track with the given name and nothing else, for tests.
    #[cfg(test)]
    pub(super) fn sample(name: &str) -> Track {
        Track {
            name: name.into(),
            title: String::new(),
            kind: "Sprint".into(),
            length: 0.0,
            race_type: RaceType::Sprint,
            route: 0.0,
            laps: 1,
            opponents: 0,
            bin: None,
            event: String::new(),
            region: None,
            open_at_start: false,
            crop: Crop::WHOLE,
            map_texture: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use nfsmw_data::gameplay::{BoxTrigger, Placement, RaceParams};

    fn race(name: &str, kind: RaceType) -> Race {
        Race {
            key: 1,
            name: name.into(),
            event: None,
            event_icon: String::new(),
            race_type: Some(kind),
            region: None,
            laps: 1,
            start: Some(Placement { position: Vec3::ZERO, heading_deg: 0.0 }),
            finish: Some(7),
            checkpoints: Vec::new(),
            barriers: Vec::new(),
            params: RaceParams::default(),
            story: Default::default(),
        }
    }

    fn finish_at(z: f32) -> BoxTrigger {
        BoxTrigger {
            key: 7,
            name: "finish".into(),
            position: Vec3::new(0.0, 0.0, z),
            heading_deg: 0.0,
            dimensions: [2.0, 40.0, 40.0],
            one_shot: false,
            fire_on_exit: false,
            particle_effect: None,
            flare_spacing: None,
            time_bonus: 0.0,
            resets_player: false,
        }
    }

    #[test]
    fn a_race_the_exe_opens_for_the_quick_race_is_open_and_one_it_keeps_out_is_not_listed() {
        let mut open = race("race_bin_10/10_3_1_knockout", RaceType::Knockout);
        open.params.quick_race_open = true;
        let mut hidden = race("race_bin_10/10_4_1_drag", RaceType::Drag);
        hidden.params.never_in_quick_race = true;
        let data = GameplayData {
            races: vec![open, hidden, race("race_bin_10/10_5_1_drag", RaceType::Drag)],
            triggers: vec![finish_at(100.0)],
            ..Default::default()
        };
        let board = Board::from_data(&data, None);
        let found: Vec<(&str, bool)> = board.tracks.iter().map(|t| (t.event.as_str(), t.open_at_start)).collect();
        assert_eq!(found, [("10.3.1", true), ("10.5.1", false)]);
    }

    #[test]
    fn reversed_route_has_its_own_name_map_and_owning_rival() {
        let mut forward = race("race_bin_03/3_3_1_knockout", RaceType::Knockout);
        forward.key = 100;
        let mut reverse = race("race_bin_02/3_3_1_r_knockout", RaceType::Knockout);
        reverse.key = 101;
        reverse.event = Some("3.3.1.r".into());
        let data = GameplayData {
            races: vec![forward, reverse],
            bins: vec![
                nfsmw_data::gameplay::Bin { number: 2, world_races: vec![101], ..Default::default() },
                nfsmw_data::gameplay::Bin { number: 3, world_races: vec![100], ..Default::default() },
            ],
            triggers: vec![finish_at(100.0)],
            ..Default::default()
        };
        let board = Board::from_data(&data, None);
        let forward = &board.tracks[0];
        let reverse = &board.tracks[1];
        assert_eq!((forward.bin, reverse.bin), (Some(3), Some(2)));
        assert_eq!(reverse.event, "3.3.1.r");
        assert_ne!(forward.map_texture, reverse.map_texture);
    }

    #[test]
    fn the_board_orders_by_event_id_and_leaves_the_challenges_out() {
        let data = GameplayData {
            races: vec![
                race("race_bin_10/10_2_1_sprint", RaceType::Sprint),
                race("race_bin_02/2_1_1_circuit", RaceType::Circuit),
                race("race_bin_challenge/19_8_1_challenge", RaceType::Challenge),
                race("race_bin_02/2_1_10_drag", RaceType::Drag),
                race("race_bin_02/2_1_2_drag", RaceType::Drag),
            ],
            triggers: vec![finish_at(2500.0)],
            ..Default::default()
        };
        let board = Board::from_data(&data, None);
        let names: Vec<&str> = board.tracks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "race_bin_02/2_1_1_circuit",
                "race_bin_02/2_1_2_drag",
                "race_bin_02/2_1_10_drag",
                "race_bin_10/10_2_1_sprint"
            ]
        );
        assert_eq!(board.tracks[0].title, "Circuit 2.1.1");
        assert_eq!(board.tracks[0].length, 2500.0);
    }
}

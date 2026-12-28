//! The race scenarios: a three-lap circuit of six racers, eight gates a lap, on its grid, under way and finished; and a
//! drag race of two.

use blackbox_vehicle::drivetrain::{DragReadout, DragShift, DragWindow};
use nfsmw_data::gameplay::RaceType;

use super::common::{HEADING, at, car, on_ground};
use crate::hud::{
    Count, HudEvent, HudState, HudTelemetry, LeaderEntry, LeaderRow, Leaders, MapBlip, Message, MessageKind, RACER,
    RaceHud, RaceInfo, RadarHud, RivalGap,
};

/// The racers, the player among them.
const RACERS: u32 = 6;
/// The laps, and the gates of each (seven checkpoints and the finish line).
const LAPS: u32 = 3;
const GATES_PER_LAP: u32 = 8;
/// The length of the whole race, metres.
const LENGTH_M: f32 = 12_600.0;
/// The name of the racer the player is measured against: a fixture label, not a game name.
const RIVAL: &str = "Racer 1";

/// The revs of a perfect start in [`intro`], and the revs it holds one after the other, [`LAUNCH_FRAMES`] each: under them, in
/// them and over them.
const LAUNCH_BAND: (f32, f32) = (5200.0, 6800.0);
const LAUNCH_REVS: [f32; 3] = [4500.0, 6100.0, 7300.0];
pub const LAUNCH_FRAMES: u64 = 240;

/// The grid: 6th of six, the countdown at three, the engine held at 4500 rpm, then in and over the band of a perfect start.
pub fn intro(frame: u64, viewport: [f32; 2]) -> HudState {
    let rpm = LAUNCH_REVS[(frame / LAUNCH_FRAMES) as usize % LAUNCH_REVS.len()];
    let race = RaceHud {
        place: RACERS,
        racers: RACERS,
        lap: Some((1, LAPS)),
        clock: 0.0,
        progress: 0.0,
        count: Some(Count::Three),
    };
    let info = RaceInfo {
        kind: RaceType::Circuit,
        next_gate: Some(on_ground(180.0, 0.0)),
        gate: Some(1),
        gates: LAPS * GATES_PER_LAP,
        remaining_m: Some(LENGTH_M),
        rival_gap: None,
    };
    let state = car(0.0, 1, rpm, viewport);
    HudState {
        race: Some(race),
        leaders: Some(board(RACERS, [0.0; 6])),
        race_info: Some(info),
        perfect_launch_range: (LAUNCH_BAND.0..=LAUNCH_BAND.1).contains(&rpm),
        telemetry: HudTelemetry { launch_band: Some(LAUNCH_BAND), ..state.telemetry },
        ..state
    }
}

/// The frames of [`start`]: the countdown's first step and how long each takes, `GO` going, and its lines, each with its last
/// frame. The third follows the second while that is still up.
const COUNT_FROM: u64 = 60;
const COUNT_STEP: u64 = 60;
const LINES: [(u64, u64, &str); 3] =
    [(310, 430, "Perfect launch"), (480, 560, "Lap time 1:02.33"), (560, 680, "Time bonus +0:12")];

/// The grid of [`intro`] with the engine in the band of a perfect start, the countdown, and the race's lines after it.
pub fn start(frame: u64, viewport: [f32; 2]) -> HudState {
    let state = intro(LAUNCH_FRAMES, viewport);
    let step = frame.checked_sub(COUNT_FROM).map(|frames| frames / COUNT_STEP);
    let count = [Count::Three, Count::Two, Count::One, Count::Go];
    let count = step.and_then(|step| count.get(step as usize)).copied();
    let line = LINES.iter().position(|(from, to, _)| (*from..*to).contains(&frame));
    let message = line.map(|i| Message::new(i as u32 + 1, LINES[i].2));
    let clock = frame.saturating_sub(COUNT_FROM + 3 * COUNT_STEP) as f32 / 60.0;
    let moving = clock > 0.0;
    HudState {
        race: state.race.map(|race| RaceHud { count, clock, ..race }),
        message,
        telemetry: match moving {
            true => HudTelemetry::default(),
            false => state.telemetry,
        },
        ..state
    }
}

/// The card some races open on: the world hides the HUD and asks for the card alone.
pub fn message_card(viewport: [f32; 2]) -> HudState {
    HudState { visible: false, message_card: true, ..car(0.0, 1, 900.0, viewport) }
}

/// Lap 2 of 3 at 187 km/h: 2nd of six, 55 % of the race done, 4.2 km left, gate 15 of 24 (checkpoint 7 of the lap)
/// next, the leader 1.42 s ahead at the last checkpoint both passed. The player has just passed checkpoint 7 and moved up
/// from 3rd.
pub fn racing(viewport: [f32; 2]) -> HudState {
    let race = RaceHud { place: 2, racers: RACERS, lap: Some((2, LAPS)), clock: 151.6, progress: 0.55, count: None };
    let info = RaceInfo {
        kind: RaceType::Circuit,
        next_gate: Some(on_ground(240.0, -12.0)),
        gate: Some(GATES_PER_LAP + 7),
        gates: LAPS * GATES_PER_LAP,
        remaining_m: Some(4200.0),
        rival_gap: Some(RivalGap { seconds: 1.42, ahead: false, name: RIVAL.to_owned() }),
    };
    let rival = MapBlip { style: RACER, position: at(38.0, 2.5), active: false, heading: Some(HEADING) };
    HudState {
        race: Some(race),
        leaders: Some(board(2, [56.3, 55.0, 54.1, 52.8, 50.2, 47.9])),
        race_info: Some(info),
        blips: vec![rival],
        events: vec![
            HudEvent::Checkpoint { number: 7, total: GATES_PER_LAP },
            HudEvent::PositionChanged { from: 3, to: 2 },
        ],
        ..car(187.0, 5, 6900.0, viewport)
    }
}

/// The cameras [`speed_trap`]'s round passes: the frame and the speed. The third is so close behind the second that its card
/// is still up.
pub const CAMERAS: [(u64, f32); 3] = [(240, 312.0), (600, 347.0), (690, 281.0)];
/// How many frames a camera's line is up, and when the round starts again.
const LINE_UP: u64 = 144;
const CAMERAS_ROUND: u64 = 960;

/// A speed trap race at 324 km/h: 2nd of six, with a camera ahead for the detector and one passed now and then
/// ([`CAMERAS`]).
pub fn speed_trap(frame: u64, viewport: [f32; 2]) -> HudState {
    const KMH: f32 = 324.0;
    let (round, at) = (frame / CAMERAS_ROUND, frame % CAMERAS_ROUND);
    let ahead = CAMERAS.iter().find_map(|(when, _)| when.checked_sub(at).filter(|frames| *frames > 0));
    let passed = CAMERAS.iter().filter(|(when, _)| *when <= at).count();
    let last = passed.checked_sub(1).map(|i| CAMERAS[i]);
    let message = last.filter(|(when, _)| at < when + LINE_UP).map(|(_, kmh)| {
        let serial = round as u32 * CAMERAS.len() as u32 + passed as u32;
        Message::of(serial, format!("+{kmh:.0} KM/H"), MessageKind::SpeedTrap { mph: (kmh * 0.621_371).round() as u32 })
    });
    let shot = last.filter(|(when, _)| *when == at).map(|(_, kmh)| HudEvent::SpeedTrap { kmh, passed: true });
    let race = RaceHud { place: 2, racers: RACERS, lap: None, clock: 74.0, progress: 0.42, count: None };
    let info = RaceInfo {
        kind: RaceType::SpeedTrap,
        next_gate: None,
        gate: None,
        gates: 0,
        remaining_m: Some(5200.0),
        rival_gap: None,
    };
    let points = [1204.0, 1187.0, 1105.0, 982.0, 871.0, 640.0];
    HudState {
        race: Some(race),
        leaders: Some(scores(2, points)),
        race_info: Some(info),
        radar: camera_ahead(ahead, KMH),
        message,
        events: shot.into_iter().collect(),
        ..car(KMH, 6, 7100.0, viewport)
    }
}

/// What the detector sees of a camera at the right of the road, `frames` before a car at `kmh` is there; nothing without
/// one and past the detector's range.
pub fn camera_ahead(frames: Option<u64>, kmh: f32) -> Option<RadarHud> {
    let distance = frames.filter(|frames| *frames > 0)? as f32 / 60.0 * kmh / 3.6;
    let right = (9.0 / distance).atan();
    (distance <= crate::hud::police::RADAR_RANGE).then(|| RadarHud::camera(-right, distance))
}

/// Over the line in 2nd at 4:47.35, slowing in 3rd: every gate passed, the leader 0.86 s ahead at the finish, the
/// results screens next.
pub fn results(viewport: [f32; 2]) -> HudState {
    let race = RaceHud { place: 2, racers: RACERS, lap: Some((LAPS, LAPS)), clock: 287.35, progress: 1.0, count: None };
    let info = RaceInfo {
        kind: RaceType::Circuit,
        next_gate: None,
        gate: None,
        gates: LAPS * GATES_PER_LAP,
        remaining_m: None,
        rival_gap: Some(RivalGap { seconds: 0.86, ahead: false, name: RIVAL.to_owned() }),
    };
    HudState {
        race: Some(race),
        leaders: Some(board(2, [100.0, 100.0, 99.2, 98.4, 97.0, 95.5])),
        race_info: Some(info),
        ..car(96.0, 3, 3800.0, viewport)
    }
}

/// How many frames [`drag`] holds each gear, and its gears; the last one has no shift up.
pub const GEAR_FRAMES: u64 = 180;
const DRAG_GEARS: u64 = 5;
/// The window of every shift of [`drag`], rpm.
const WINDOW: DragWindow = DragWindow { good: 6600.0, perfect: 7000.0 };
/// The revs a gear starts at, and for each gear with a shift the revs of that shift and what it counts as.
const DRAG_LOW: f32 = 4300.0;
const SHIFTS: [(f32, DragShift); 4] =
    [(7250.0, DragShift::Perfect), (7750.0, DragShift::OverRev), (6850.0, DragShift::Good), (6200.0, DragShift::Early)];

/// A drag race of two, the player ahead: the revs climb through each gear in [`GEAR_FRAMES`], the four shifts are rated
/// perfect, over-revved, good and early, and the engine heats up in the over-revved gear and cools after it. It starts over
/// after the top gear.
pub fn drag(frame: u64, viewport: [f32; 2]) -> HudState {
    let gear = (frame / GEAR_FRAMES % DRAG_GEARS) as usize;
    let along = (frame % GEAR_FRAMES) as f32 / (GEAR_FRAMES - 1) as f32;
    let shift = SHIFTS.get(gear);
    let rpm = DRAG_LOW + (shift.map_or(7100.0, |(to, _)| *to) - DRAG_LOW) * along;
    let red_line = car(0.0, 1, rpm, viewport).red_line;
    let potential = match rpm {
        rpm if rpm >= red_line => DragShift::OverRev,
        rpm if rpm >= WINDOW.perfect => DragShift::Perfect,
        rpm if rpm >= WINDOW.good => DragShift::Good,
        _ => DragShift::Early,
    };
    let heat = match gear {
        1 => 0.65 * along,
        2 => 0.65 * (1.0 - along),
        _ => 0.0,
    };
    let readout = DragReadout {
        heat,
        potential: shift.map(|_| potential),
        last: gear.checked_sub(1).map(|before| SHIFTS[before].1),
        window: shift.map(|_| WINDOW),
    };
    let race = RaceHud { place: 1, racers: 2, lap: None, clock: frame as f32 / 60.0, progress: 0.4, count: None };
    let info = RaceInfo {
        kind: RaceType::Drag,
        next_gate: Some(on_ground(240.0, 0.0)),
        gate: Some(1),
        gates: 1,
        remaining_m: Some(960.0),
        rival_gap: None,
    };
    let kmh = 70.0 + 45.0 * (gear as f32 + along);
    let state = car(kmh, gear as i32 + 1, rpm, viewport);
    HudState {
        drag: true,
        race: Some(race),
        race_info: Some(info),
        telemetry: HudTelemetry { drag: Some(readout), throttle: 1.0, ..state.telemetry },
        ..state
    }
}

/// The leaderboard with the player in `player_place` and each place's share of the race done, first place first. The
/// rival names are fixture labels.
fn board(player_place: u32, percents: [f32; 6]) -> Leaders {
    Leaders::pick(entries(player_place, percents.map(|percent| (percent, 0.0))), LENGTH_M, false)
}

/// The leaderboard of a speed trap race: each place's points, first place first.
fn scores(player_place: u32, points: [f32; 6]) -> Leaders {
    Leaders::pick(entries(player_place, points.map(|points| (42.0, points))), LENGTH_M, true)
}

/// The racers by their place, each with its share of the race done and its points.
fn entries(player_place: u32, racers: [(f32, f32); 6]) -> Vec<LeaderEntry> {
    racers
        .into_iter()
        .enumerate()
        .map(|(i, (percent, points))| {
            let place = i as u32 + 1;
            let player = place == player_place;
            let name = match player {
                true => "Player".to_owned(),
                false => format!("Racer {place}"),
            };
            LeaderEntry { place, player, row: LeaderRow { name, percent, points, out: false, busted: false } }
        })
        .collect()
}

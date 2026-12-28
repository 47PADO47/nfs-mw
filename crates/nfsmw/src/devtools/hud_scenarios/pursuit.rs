//! The chase scenarios: one heat-3 chase, seen in each of its phases. Only what the player can fairly know is placed
//! (`hud/state/police.rs`): the cops in sight, the helicopter while it sees the player, the roadblocks once reported, and
//! where the police last saw the player.

use blackbox_pursuit::{EndReason, Fines, Infraction, InfractionLog};
use blackbox_text::label_hash;

use super::common::{HEADING, at, car, career};
use super::race;
use crate::hud::{
    BoardSlot, COP, HELICOPTER, HelicopterIntel, HudContext, HudEvent, HudState, HudTelemetry, LastKnown, MapBlip,
    Message, MilestoneBoard, MilestoneDisplay, PoliceIntel, PursuitEndCard, PursuitHud, PursuitPhase, ROADBLOCK,
    RadarHud, Wreck,
};

/// The chase's heat.
const HEAT: u32 = 3;
/// The cop cars that have joined the chase, and the ones damaged or wrecked so far.
const UNITS: u32 = 9;
const DAMAGED: u32 = 2;
const WRECKED: u32 = 2;
/// The cost to state so far.
const COST_TO_STATE: u32 = 48_600;

/// Two minutes fourteen in at 172 km/h: two cops behind in sight, the helicopter overhead with the player in sight, a
/// roadblock reported up the road. The chase has just begun for the HUD: the phase, the heat, the helicopter and the
/// roadblock are new.
pub fn active(viewport: [f32; 2]) -> HudState {
    let cops = [at(-35.0, 4.0), at(-62.0, -6.0)];
    let helicopter = at(-20.0, 30.0);
    let roadblock = at(650.0, 0.0);
    let intel = PoliceIntel {
        sightings: cops.to_vec(),
        last_known: Some(LastKnown { position: at(0.0, 0.0), age_secs: 0.0 }),
        helicopter: Some(HelicopterIntel::new(true, helicopter)),
        roadblock_reported: true,
        roadblocks: vec![roadblock],
        ..intel()
    };
    let mut blips: Vec<MapBlip> =
        cops.iter().map(|&position| MapBlip { style: COP, position, active: true, heading: Some(HEADING) }).collect();
    blips.push(MapBlip { style: HELICOPTER, position: helicopter, active: true, heading: Some(HEADING) });
    blips.push(MapBlip { style: ROADBLOCK, position: roadblock, active: false, heading: None });
    HudState {
        pursuit_phase: PursuitPhase::Active,
        pursuit: Some(PursuitHud { secs: 134.0, busted: 0.15, ..board() }),
        busted: 0.15,
        police_intel: intel,
        blips,
        cop_nearby: true,
        radar: Some(RadarHud::cop(3.03, 35.2)),
        events: vec![
            HudEvent::PhaseChanged { from: PursuitPhase::None, to: PursuitPhase::Active },
            HudEvent::HeatUp { level: HEAT },
            HudEvent::Infraction(Infraction::Assault),
            HudEvent::HelicopterTracking,
            HudEvent::RoadblockReported,
        ],
        ..chase(car(172.0, 5, 6400.0, viewport))
    }
}

/// Contact lost three seconds ago at 141 km/h: no cop in sight, the helicopter still flying but blind, the search
/// working from where the police last saw the player. The HUD state has one last-known place, the police's, not one per
/// cop.
pub fn search(viewport: [f32; 2]) -> HudState {
    let intel = PoliceIntel {
        last_known: Some(LastKnown { position: at(-120.0, 0.0), age_secs: 3.0 }),
        helicopter: Some(HelicopterIntel::new(false, at(-300.0, 80.0))),
        ..intel()
    };
    HudState {
        pursuit_phase: PursuitPhase::Search,
        pursuit: Some(PursuitHud { secs: 151.0, ..board() }),
        police_intel: intel,
        events: vec![
            HudEvent::PhaseChanged { from: PursuitPhase::Active, to: PursuitPhase::Search },
            HudEvent::ContactLost,
        ],
        ..chase(car(141.0, 4, 5900.0, viewport))
    }
}

/// The cool-down meter up and 40 % done, the player parked in a hiding spot that has latched 60 % of its way.
pub fn cooldown(viewport: [f32; 2]) -> HudState {
    let intel = PoliceIntel { last_known: Some(LastKnown { position: at(-260.0, 40.0), age_secs: 14.0 }), ..intel() };
    HudState {
        pursuit_phase: PursuitPhase::Cooldown,
        pursuit: Some(PursuitHud { secs: 178.0, evade: 0.4, cooldown: true, hiding: Some(0.6), ..board() }),
        police_intel: intel,
        events: vec![
            HudEvent::PhaseChanged { from: PursuitPhase::Search, to: PursuitPhase::Cooldown },
            HudEvent::CooldownStarted,
        ],
        ..chase(car(0.0, 1, 900.0, viewport))
    }
}

/// Got away after 4:05: the cool-down full, the end card's phase held, the bounty banked.
pub fn escape(viewport: [f32; 2]) -> HudState {
    let ended = PursuitEndCard { reason: EndReason::Evaded, cops_destroyed: 3, secs: 245.0, since_end: 1.0 };
    HudState {
        pursuit_phase: PursuitPhase::Escaped,
        pursuit: Some(PursuitHud { secs: 245.0, evade: 1.0, cooldown: true, ..board() }),
        career_bounty: Some(162_500),
        context: HudContext { pursuit_end: Some(ended), ..HudContext::default() },
        events: vec![
            HudEvent::PhaseChanged { from: PursuitPhase::Cooldown, to: PursuitPhase::Escaped },
            HudEvent::Escaped,
        ],
        ..chase(car(52.0, 2, 3100.0, viewport))
    }
}

/// The cop cars [`takedown`]'s round wrecks: the frame, the car, its points and the destruction multiplier. The first one is
/// alone, the others follow each other inside one destruction window.
const WRECKS: [(u64, &str, u32, u32); 4] = [
    (60, "copmidsize", 2_500, 1),
    (300, "copmidsize", 2_500, 1),
    (390, "copghost", 5_000, 2),
    (480, "copgto", 10_000, 3),
];
/// How many frames a takedown line is up, and when the round starts again.
const LINE_UP: u64 = 144;
const WRECKS_ROUND: u64 = 720;

/// The chase under way while cop cars are wrecked ([`WRECKS`]), each with its line in the language's words when the table is
/// loaded.
pub fn takedown(frame: u64, viewport: [f32; 2]) -> HudState {
    let (round, at) = (frame / WRECKS_ROUND, frame % WRECKS_ROUND);
    let mut wrecks = WRECKS.iter().filter(|(when, ..)| *when <= at);
    let told = wrecks.clone().count() as u32;
    let earned: u32 = wrecks.clone().map(|&(_, _, points, combo)| points * combo).sum();
    let message = wrecks.next_back().filter(|(when, ..)| at < when + LINE_UP).map(|&(_, car, points, combo)| {
        let (serial, bounty) = (round as u32 * WRECKS.len() as u32 + told, points * combo);
        crate::hud::takedown::message(serial, car, bounty, combo).unwrap_or_else(|| {
            let wreck = Wreck { car: "Cop Car".to_owned(), bounty, combo };
            Message::takedown(serial, format!("Cop Car\nCombo Bounty: {bounty}"), wreck)
        })
    });
    let state = active(viewport);
    HudState {
        message,
        pursuit: state.pursuit.map(|chase| PursuitHud { cops_destroyed: WRECKED + told, ..chase }),
        context: HudContext { chase_bounty: Some(12_500 + earned), ..state.context.clone() },
        ..state
    }
}

/// The frames of [`backup`]'s round: when it is called, when it is there, and when the round starts again.
pub const CALLED: u64 = 60;
pub const THERE: u64 = 900;
const BACKUP_ROUND: u64 = 1140;

/// The chase under way with the police closing in: backup is called for in 14 seconds, comes, and rests for a while.
pub fn backup(frame: u64, viewport: [f32; 2]) -> HudState {
    let at = frame % BACKUP_ROUND;
    let backup_eta = match at >= CALLED {
        true => THERE.saturating_sub(at) as f32 / 60.0,
        false => 0.0,
    };
    let busted = 0.1 + 0.6 * at.min(THERE) as f32 / THERE as f32;
    let state = active(viewport);
    HudState { busted, pursuit: state.pursuit.map(|chase| PursuitHud { busted, backup_eta, ..chase }), ..state }
}

/// The frames of [`race_chase`]'s round: when the police lose the player, when the race is over, and when it starts again.
pub const COOLS: u64 = 240;
pub const OVER: u64 = 480;
const RACE_CHASE_ROUND: u64 = 720;

/// The race of [`race::racing`] with the police in sight of the player, then with the cool-down, and at last that same
/// chase with the race behind it.
pub fn race_chase(frame: u64, viewport: [f32; 2]) -> HudState {
    let at = frame % RACE_CHASE_ROUND;
    let chase = match at < COOLS {
        true => backup(CALLED + at, viewport),
        false => cooldown(viewport),
    };
    if at >= OVER {
        return chase;
    }
    let race = race::racing(viewport);
    HudState { race: race.race, leaders: race.leaders, race_info: race.race_info, ..chase }
}

/// The frames of [`speedbreaker`]'s round: when it is used, when it is let go, and when the round starts again.
const USED: u64 = 120;
const LET_GO: u64 = 480;
const ROUND: u64 = 600;

/// The chase under way: the Speedbreaker comes on after two seconds, runs down from nine tenths to one, and rests again.
pub fn speedbreaker(frame: u64, viewport: [f32; 2]) -> HudState {
    let at = frame % ROUND;
    let spent = (at.clamp(USED, LET_GO) - USED) as f32 / (LET_GO - USED) as f32;
    HudState { speedbreaker: 0.9 - 0.8 * spent, speedbreaker_active: (USED..LET_GO).contains(&at), ..active(viewport) }
}

/// The frames of [`charges`]' round: the nitrous burns from the first to the second and is back from the third to the fourth;
/// the Speedbreaker fills over the same time.
const BURN: (u64, u64) = (60, 210);
const REFILL: (u64, u64) = (300, 540);
const CHARGES_ROUND: u64 = 780;
/// How much heat a frame adds.
const HEAT_A_FRAME: f32 = 0.0012;

/// The chase under way: the nitrous burns to nothing and refills, the Speedbreaker fills from nothing, and the heat goes up a
/// level on the way.
pub fn charges(frame: u64, viewport: [f32; 2]) -> HudState {
    let at = frame % CHARGES_ROUND;
    let share = |(from, to): (u64, u64)| (at.clamp(from, to) - from) as f32 / (to - from) as f32;
    let state = active(viewport);
    HudState {
        nos: 1.0 - share(BURN) + share(REFILL),
        speedbreaker: share(REFILL),
        vehicle_heat: 2.5 + HEAT_A_FRAME * at as f32,
        telemetry: HudTelemetry { nos_burning: (BURN.0..BURN.1).contains(&at), ..state.telemetry },
        ..state
    }
}

/// The frames on which the third and the fourth cop car of [`milestones`] are damaged; the fourth reaches the goal.
pub const RISE_FRAME: u64 = 300;
pub const REACHED_FRAME: u64 = 600;

/// The chase under way in the career, with the four milestones of a bin on the board: the length runs, the cops damaged
/// rise on [`RISE_FRAME`] and reach their goal on [`REACHED_FRAME`], the bounty climbs every second, and the roadblocks
/// were done before.
pub fn milestones(frame: u64, viewport: [f32; 2]) -> HudState {
    let damaged = DAMAGED + u32::from(frame >= RISE_FRAME) + u32::from(frame >= REACHED_FRAME);
    let seconds = (frame / 60) as f32;
    let bounty = 12_500 + 50 * (frame / 60) as u32;
    // The icons are the original's own, by their texture keys, and the names its short ones, by their number.
    let slot = |icon, name: u32, display, value: f32, goal: f32| BoardSlot {
        icon,
        label: Some(label_hash(&format!("BLACKLIST_PURSUIT_MILESTONES_{name:02}_SHORT"))),
        display,
        value,
        goal,
        done: value >= goal,
    };
    let slots = vec![
        slot(0x950F_CEBC, 1, MilestoneDisplay::Time, 134.0 + seconds, 300.0),
        slot(0x88E8_DE9E, 7, MilestoneDisplay::Number, damaged as f32, 4.0),
        slot(0xB4E6_456B, 3, MilestoneDisplay::Number, bounty as f32, 25_000.0),
        slot(0xC439_59D2, 6, MilestoneDisplay::Number, 3.0, 3.0),
    ];
    let state = active(viewport);
    HudState {
        pursuit: state.pursuit.map(|chase| PursuitHud { secs: 134.0 + seconds, ..chase }),
        context: HudContext { chase_bounty: Some(bounty), ..state.context.clone() },
        cops_damaged: damaged,
        milestone_board: Some(MilestoneBoard { slots }),
        ..state
    }
}

/// The chase's own numbers on top of the car: the heat, the units, the career numbers and what the police know.
fn chase(state: HudState) -> HudState {
    HudState {
        vehicle_heat: HEAT as f32,
        cops_engaged: UNITS,
        cops_damaged: DAMAGED,
        police_intel: intel(),
        ..career(state)
    }
}

/// The pursuit board with the wrecked cops counted, the rest at rest.
fn board() -> PursuitHud {
    let mut infractions = InfractionLog::default();
    for infraction in [Infraction::Racing, Infraction::Speeding, Infraction::Assault] {
        infractions.record(infraction, &Fines::new([0; 8]));
    }
    PursuitHud { cops_destroyed: WRECKED, infractions, ..PursuitHud::default() }
}

/// What the police side of the HUD always knows in a chase: the cost to state and the units involved.
fn intel() -> PoliceIntel {
    PoliceIntel { cost_to_state: COST_TO_STATE, units_involved: UNITS, ..PoliceIntel::default() }
}

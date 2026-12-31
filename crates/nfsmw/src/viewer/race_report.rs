//! What a finished race tells the post-race screen (`PostRace_Results.fng`, `frontend/post_race.rs`), and what the
//! screen answers. Plain data: the world builds it, the front end shows it.

use crate::i18n::t;
use blackbox_pursuit::InfractionLog;
use blackbox_race::{RacerStats, StageMark};
use nfsmw_career::milestones::StatType;
use nfsmw_data::gameplay::RaceType;

/// One lap of a racer: its time and the place the racer held at the end of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReportLap {
    /// Seconds the lap took.
    pub time: f32,
    /// 1 for first, among the racers that had crossed that lap's line by then.
    pub place: u32,
}

/// One racer's results.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportRacer {
    pub name: String,
    /// The final place, 1 for first.
    pub place: u32,
    /// The finish time; `None` for a racer that did not finish.
    pub time: Option<f32>,
    pub laps: Vec<ReportLap>,
    /// The top speed, the stage marks and the drag marks of the run (`blackbox_race::RacerStats`).
    pub stats: RacerStats,
    /// The average speed over the run, m/s.
    pub average_speed: f32,
    /// Seconds behind the winner; `None` for the winner and for a racer that did not finish.
    pub time_behind: Option<f32>,
    /// How many times the racer ran into traffic.
    pub collisions: u32,
    /// The race time at each checkpoint the racer reached (the tollbooths of a tollbooth race).
    pub checkpoints: Vec<f32>,
    /// The racer was knocked out, including a co-op timeout.
    pub knocked_out: bool,
    /// A crash destroyed the car before it could finish.
    pub totalled: bool,
    /// The speed through each speed trap, m/s, `None` for a trap not passed.
    pub traps: Vec<Option<f32>>,
    /// What overtime took from the sum of `traps`, m/s.
    pub points_lost: f32,
}

impl ReportRacer {
    /// A racer with only a name, a place and a time: no laps, no statistics.
    pub fn bare(name: &str, place: u32, time: Option<f32>) -> Self {
        Self {
            name: name.to_owned(),
            place,
            time,
            laps: Vec::new(),
            stats: RacerStats::default(),
            average_speed: 0.0,
            time_behind: None,
            collisions: 0,
            checkpoints: Vec::new(),
            knocked_out: false,
            totalled: false,
            traps: Vec::new(),
            points_lost: 0.0,
        }
    }
}

/// The record a completed time trial set, independent of the playback target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialResult {
    PersonalBest,
    CarBest,
    Finished,
    Unsaved,
}

/// What a finish photo reports. The backdrop selects the layout independently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoKind {
    /// The signed difference from the previous track or model record, if one existed.
    TimeTrial { result: TrialResult, delta_ms: Option<i32> },
    /// Time and finishing speed.
    Sprint,
    /// Time and finishing speed with the strip's default backdrop.
    Drag,
    /// A speed-trap race's summed speeds.
    SpeedTotal,
    /// The run, speed and time remaining.
    Tollbooth,
    /// A speed trap crossed in free roam: the speed and the bounty (`SPEEDTRAP_GROUP`).
    SpeedTrap,
}

/// The backdrops of `GLOBAL/HUDTEXTURESPHOTOFINISH.BIN`: a polaroid on gravel and leaves whose picture is transparent, so
/// the world seen through it is the photo (`docs/specs/race-finish-effects.md` section 2). A race names one.
pub const PHOTO_PICTURES: [&str; 4] =
    ["PHOTOFINISH_SPRINT", "PHOTOFINISH_RIVAL", "PHOTOFINISH_DRAG", "PHOTOFINISH_TOOBOOTH"];

impl PhotoKind {
    pub fn trial_summary(self) -> Option<(String, Option<String>)> {
        let Self::TimeTrial { result, delta_ms } = self else { return None };
        let title = match result {
            TrialResult::Unsaved => t!("hud-trial-unsaved"),
            TrialResult::Finished => t!("options-time-trial"),
            TrialResult::PersonalBest => t!("hud-trial-record"),
            TrialResult::CarBest => t!("hud-trial-car-record"),
        };
        Some((title, delta_ms.map(|ms| t!("hud-trial-difference", delta = format!("{:+.2}", ms as f32 / 1000.0)))))
    }

    /// The backdrop the kind takes when its race names none the pack has.
    pub fn default_picture(self) -> Option<&'static str> {
        match self {
            PhotoKind::TimeTrial { .. } | PhotoKind::Sprint | PhotoKind::SpeedTotal => Some(PHOTO_PICTURES[0]),
            PhotoKind::Drag => Some(PHOTO_PICTURES[2]),
            PhotoKind::Tollbooth => Some(PHOTO_PICTURES[3]),
            PhotoKind::SpeedTrap => None,
        }
    }
}

/// The backdrop of a race's photo: the texture its data names when the pack has it (7 races of the install name
/// `PhotoFinish_Sprint.tga`, which it does not), else the kind's own.
pub fn photo_picture(named: Option<&str>, kind: PhotoKind, career_boss: bool) -> Option<&'static str> {
    if career_boss {
        return Some(PHOTO_PICTURES[1]);
    }
    let known = named.and_then(|name| PHOTO_PICTURES.iter().find(|known| known.eq_ignore_ascii_case(name.trim())));
    known.copied().or_else(|| kind.default_picture())
}

/// What the win photo shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhotoReport {
    pub kind: PhotoKind,
    /// The backdrop texture (one of [`PHOTO_PICTURES`]); `None` leaves the package's own picture hidden, as the speed
    /// trap's photo does.
    pub picture: Option<&'static str>,
    pub cash: u32,
    /// Seconds of the race.
    pub time: f32,
    /// The speed it shows, m/s.
    pub speed: f32,
    /// A tollbooth race: seconds left at the line, and the seconds the bonus checkpoints gave.
    pub time_left: f32,
    /// A speed trap: the bounty paid.
    pub bounty: u32,
}

/// What the page of a photo tells the world the photo is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoMoment {
    /// The shutter went, on a page of the look's own: of a race that was `won` or of a speed trap, without a burst of light
    /// when the player wants fewer flashes (`calm`).
    Taken { won: bool, calm: bool },
    /// The player is done with a speed trap's photo.
    Dismissed,
}

/// Which rows `PostRace_Pursuit.fng` shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PursuitPage {
    /// A pursuit challenge's rows, the challenge's own row as `value / goal` (`PursuitReport::ROWS`).
    #[default]
    Challenge,
    /// The original's pursuit page after an escape in free roam: duration, cops damaged and immobilized, spike strips
    /// and roadblocks dodged, cost to state and unserved infractions (`docs/specs/pursuit-escape-results.md`).
    Chase,
}

/// The numbers of a chase, for `PostRace_Pursuit.fng`: a pursuit challenge's, or an escape's in free roam.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PursuitReport {
    /// Seconds of the chase.
    pub secs: f32,
    /// Seconds the escape took; `None` when the chase did not end in one.
    pub evasion: Option<f32>,
    pub cops_damaged: u32,
    pub cops_destroyed: u32,
    pub roadblocks_dodged: u32,
    pub spike_strips_dodged: u32,
    pub cost_to_state: u32,
    /// The challenge's: the chase's infractions. The free-roam page's: the car's unserved infractions after it.
    pub infractions: u32,
    /// The row the challenge asked for (`PursuitReport::ROWS` index) and the value it had to reach.
    pub goal: Option<(usize, f32)>,
    pub page: PursuitPage,
    /// The chase's infractions: the infractions page ticks them.
    pub committed: InfractionLog,
    /// The milestones page of an escape in free roam: the milestones of the career's current bin, in order.
    pub milestones: [Option<MilestoneLine>; MILESTONE_LINES],
}

/// The milestone lines the statistics screen has room for.
pub const MILESTONE_LINES: usize = 9;

/// One line of the statistics screen's milestones page (`docs/specs/pursuit-escape-results.md` section 3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MilestoneLine {
    pub stat: StatType,
    /// The language label of its short name (`BLACKLIST_PURSUIT_MILESTONES_NN_SHORT`); `None` when the data names none.
    pub label: Option<u32>,
    /// The statistic's current value, 0 when it is not set.
    pub value: f32,
    pub goal: f32,
    pub status: MilestoneStatus,
}

/// How a milestone line is marked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MilestoneStatus {
    /// Neither at stake nor complete: an empty box, and the value against the goal.
    Open,
    /// Passed in this chase and banked on its escape: ticked, the goal alone.
    AtStake,
    /// Banked: ticked and dimmed, the goal alone.
    Complete,
}

impl PursuitReport {
    /// The rows of the screen, top to bottom.
    pub const ROWS: [&'static str; 6] =
        ["Length", "Escape Within", "Cops Damaged", "Cops Destroyed", "Roadblocks Dodged", "Cost to State Achieved"];

    /// A report for `nfsmw view-screen`.
    pub fn sample() -> Self {
        Self {
            secs: 95.5,
            evasion: Some(95.5),
            cops_damaged: 12,
            cops_destroyed: 3,
            roadblocks_dodged: 2,
            spike_strips_dodged: 1,
            cost_to_state: 25_000,
            infractions: 4,
            goal: Some((2, 12.0)),
            page: PursuitPage::Challenge,
            committed: InfractionLog::default(),
            milestones: [None; MILESTONE_LINES],
        }
    }
}

/// The finished race, the player first.
#[derive(Debug, Clone, PartialEq)]
pub struct RaceReport {
    /// The player first, then the opponents in grid order.
    pub racers: Vec<ReportRacer>,
    /// The kind of race: it picks the pages' rows (`frontend/post_race`).
    pub kind: RaceType,
    /// The laps of the course (1 for a sprint).
    pub laps: u32,
    /// The photo of a win; `None` for a race that was not won.
    pub photo: Option<PhotoReport>,
    /// A pursuit challenge's chase: it takes `PostRace_Pursuit.fng`, and `racers` is empty.
    pub pursuit: Option<PursuitReport>,
    /// What leaving the screen asks after a race the player did not win (`docs/specs/race-loss-retry.md`).
    pub retry: nfsmw_career::story::LossRule,
    /// The rival (a bin) whose page of races follows the photo; `None` when no race against a rival is left.
    pub rival_page: Option<u8>,
}

impl PhotoReport {
    /// A photo for `nfsmw view-screen`.
    pub fn sample() -> Self {
        Self {
            kind: PhotoKind::Sprint,
            picture: PhotoKind::Sprint.default_picture(),
            cash: 1200,
            time: 80.5,
            speed: 70.0,
            time_left: 0.0,
            bounty: 0,
        }
    }
}

impl RaceReport {
    /// A report for `nfsmw view-screen`: a sprint of four racers, the numbers of the original's screenshots.
    pub fn sample() -> Self {
        let stage = |time: f32, place: u32| Some(StageMark { time, place });
        let racer = |name: &str, place: u32, time: f32, behind: Option<f32>| {
            let mut racer = ReportRacer::bare(name, place, Some(time));
            racer.stats.top_speed = 55.0;
            racer.stats.stages = [
                stage(time * 0.18, place),
                stage(time * 0.35, place),
                stage(time * 0.55, place),
                stage(time * 0.81, place),
            ];
            racer.average_speed = 35.3;
            racer.time_behind = behind;
            racer.collisions = place;
            racer
        };
        let mut player = racer("stock", 1, 172.51, None);
        player.stats.top_speed = 123.0 / 2.236_94;
        player.average_speed = 79.0 / 2.236_94;
        player.collisions = 3;
        player.stats.stages = [stage(30.36, 1), stage(59.92, 1), stage(95.19, 1), stage(140.29, 1)];
        Self {
            racers: vec![
                player,
                racer("Sully", 2, 175.20, Some(2.69)),
                racer("Rhino", 3, 181.90, Some(9.39)),
                racer("Dingo", 4, 190.40, Some(17.89)),
            ],
            kind: RaceType::Sprint,
            laps: 1,
            photo: Some(PhotoReport::sample()),
            pursuit: None,
            retry: Default::default(),
            rival_page: None,
        }
    }

    /// A circuit report: the player and three opponents over three laps.
    #[cfg(test)]
    pub fn sample_circuit() -> Self {
        let lap = |time: f32, place: u32| ReportLap { time, place };
        let racer = |name: &str, place: u32, laps: Vec<ReportLap>| {
            let mut racer = ReportRacer::bare(name, place, Some(laps.iter().map(|l| l.time).sum()));
            racer.laps = laps;
            racer.stats.top_speed = 60.0;
            racer.average_speed = 40.0;
            racer
        };
        Self {
            racers: vec![
                racer("stock", 2, vec![lap(61.2, 2), lap(59.8, 2), lap(60.1, 2)]),
                racer("Sully", 1, vec![lap(60.4, 1), lap(59.1, 1), lap(59.9, 1)]),
                racer("Rhino", 3, vec![lap(63.0, 3), lap(61.5, 3), lap(62.2, 3)]),
                racer("Dingo", 4, vec![lap(64.8, 4), lap(63.9, 4), lap(63.3, 4)]),
            ],
            kind: RaceType::Circuit,
            laps: 3,
            photo: Some(PhotoReport::sample()),
            pursuit: None,
            retry: Default::default(),
            rival_page: None,
        }
    }
}

/// What the post-race screen asks the race to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaceAnswer {
    /// Run the same race again.
    Restart,
    /// Leave the race and go on in free roam.
    Exit,
    /// Give up the race in progress and go on in free roam, with no result.
    Abandon,
}

/// One row of the rewards screen: the chase's time or wrecks, or a milestone it banked.
#[derive(Debug, Clone, PartialEq)]
pub struct RewardLine {
    /// What was achieved, for example `Pursuit Duration` or `10 Police Cars Destroyed`.
    pub text: String,
    /// The bounty it paid.
    pub bounty: u32,
    /// The texture of its icon in `PostRace_MilestoneRewards.fng`.
    pub icon: &'static str,
    /// Whether it is a milestone, and not what every chase pays.
    pub milestone: bool,
}

/// What `PostRace_MilestoneRewards.fng` shows after a chase: its rows one at a time, the total adding up as they come
/// (`docs/specs/pursuit-escape-results.md`).
#[derive(Debug, Clone, PartialEq)]
pub struct RewardsReport {
    pub lines: Vec<RewardLine>,
    /// The chase's statistics page, which Continue opens (an escape in free roam); `None` goes back to the game.
    pub pursuit: Option<PursuitReport>,
}

impl RewardsReport {
    /// A report for `nfsmw view-screen`: an escape in free roam with its duration, its wrecks and one milestone, whose
    /// Continue opens the statistics page.
    pub fn sample() -> Self {
        let line = |text: &str, bounty, icon| RewardLine { text: text.into(), bounty, icon, milestone: false };
        Self {
            lines: vec![
                line("Pursuit Duration", 2500, "Milestone_Pursuit_Duration"),
                line("Immobilized Police Vehicles: 3", 1500, "Cops_TakenOut_Icon"),
                RewardLine { milestone: true, ..line("10 Police Cars Destroyed", 5000, "Cops_TakenOut_Icon") },
            ],
            pursuit: Some(PursuitReport { goal: None, page: PursuitPage::Chase, ..PursuitReport::sample() }),
        }
    }

    /// The same for a chase that paid as much as one can: every kind of milestone of a stage and more than a million.
    pub fn sample_full() -> Self {
        let milestone = |text: &str, bounty, icon| RewardLine { text: text.into(), bounty, icon, milestone: true };
        let Self { mut lines, pursuit } = Self::sample();
        (lines[0].bounty, lines[1].bounty) = (320_000, 185_000);
        lines.extend([
            milestone("Chase for 12:00", 75_000, "Milestone_Pursuit_MinTime"),
            milestone("Escape Within 04:30", 60_000, "Milestone_Pursuit_MaxTime"),
            milestone("500,000 Bounty in One Chase", 250_000, "Milestone_PursuitBounty"),
            milestone("750,000 Cost to State", 125_000, "Milestone_Cost_To_State"),
            milestone("14 Roadblocks Dodged", 90_000, "Milestone_Roadblocks"),
            milestone("25 Police Cars Hit", 45_000, "Cops_Damaged_Icon"),
            milestone("8 Infractions in One Chase", 55_000, "Milestone_Infractions"),
            milestone("9 Spike Strips Dodged", 40_000, "Milestone_SpikeStrips"),
        ]);
        Self { lines, pursuit }
    }
}
